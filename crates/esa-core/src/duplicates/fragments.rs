//! # Fragments
//!
//! The pieces of one file that are large enough to compare, each with its outline.

use std::ops::Range;

use esa_grammars::{Grammar, Node, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use super::shape::{Outline, Shape};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::adapter_for;
use crate::test_file::is_test_file;
use crate::traversal::{Step, walk};

/// One piece of a file that is large enough to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The piece's outline (`shape`): what it shares with every piece that could be a copy.
    pub outline: Shape,
    /// How many tokens the piece holds, comments left out.
    pub tokens: usize,
    /// The offsets the piece spans, in UTF-16 units from the start of the text.
    pub span: Range<usize>,
    /// The piece's first and last line, counted from 1.
    pub lines: (usize, usize),
}

/// A node the walk has left: what it holds, for its parent and for the list of fragments.
struct Candidate<'tree> {
    node: Node<'tree>,
    tokens: usize,
    outline: Shape,
    /// Whether one child holds all of the node's tokens, so the node only wraps that child.
    wrapper: bool,
}

/// A node the walk has entered and not yet left.
struct Open {
    tokens: usize,
    outline: Outline,
    /// The candidates among the node's children, by their place in the list of candidates.
    large_children: Vec<usize>,
}

impl Open {
    fn of(node: Node) -> Self {
        Self {
            tokens: 0,
            outline: Outline::of_kind(node.kind_id()),
            large_children: Vec::new(),
        }
    }

    /// The node as a candidate, now that all its children are counted.
    fn close<'tree>(
        self,
        node: Node<'tree>,
        marks: &Marks,
        found: &[Candidate],
    ) -> Candidate<'tree> {
        let kind = node.kind_id();
        let (tokens, outline) = if marks.left_out.contains(&node.id()) {
            (0, Outline::of_token(kind))
        } else if marks.is_name(node) {
            (1, Outline::of_name(kind))
        } else if node.child_count() == 0 {
            (1, Outline::of_token(kind))
        } else {
            (self.tokens, self.outline.closed())
        };
        let wrapper = self
            .large_children
            .iter()
            .any(|child| found[*child].tokens == tokens);
        Candidate {
            node,
            tokens,
            outline,
            wrapper,
        }
    }

    /// Count a child that was just closed, which is listed at `place` when it is large enough.
    ///
    /// invariant: a child without tokens adds nothing to the outline, so a comment, an import,
    /// or a test scope between two statements does not make them a different piece.
    fn count(&mut self, child: &Candidate, place: Option<usize>) {
        if child.tokens > 0 {
            self.tokens += child.tokens;
            self.outline.child(child.outline);
        }
        self.large_children.extend(place);
    }
}

/// The fragments of one file.
///
/// invariant: a node that only wraps one child, adding no token, is no fragment of its own, so
/// of an expression and the statement that only wraps it, the expression is the fragment. The
/// same code then has the same shape as a statement and as a part of a larger expression, and
/// any fragment that lies inside another holds fewer tokens than it.
/// invariant: a comment is no token and no part of an outline, so commenting a copy does not
/// hide it.
/// invariant: the cost is one walk of the file, however deeply its tree nests.
/// decision: a piece that contains a syntax error is left out. Its tree is the parser's guess,
/// and two guesses that agree say nothing about the code.
/// decision: test code has no fragments unless the settings include test files: a test file
/// (`is_compared`), and a test scope inside another file. Tests repeat their arrangement on
/// purpose, and each case is clearer for being whole.
/// decision: what a contract dictates is no fragment (`marks`): the `impl` of a trait and the
/// signatures of its methods. It is still a part of the fragments around it, so a file that is
/// copied whole is found, and the bodies of the methods are fragments as any other code is.
/// decision: an import is no token either. Files that use the same things import the same
/// things, and that is not a decision written twice.
pub fn fragments(
    file: SourceFile,
    grammar: Grammar,
    settings: &Settings,
) -> Result<Vec<Fragment>, AnalysisError> {
    if !is_compared(file.name, settings) {
        return Ok(Vec::new());
    }
    let parsed = ParsedSource::parse(grammar, file.text).map_err(AnalysisError::Parse)?;
    let marks = marks(&parsed, adapter_for(grammar), settings);
    let found = candidates(parsed.tree().root_node(), &marks, settings.min_tokens)
        .into_iter()
        .filter(|candidate| is_fragment(candidate, &marks))
        .map(|candidate| Fragment {
            outline: candidate.outline,
            tokens: candidate.tokens,
            span: parsed.span_of(candidate.node),
            lines: (
                parsed.start_of(candidate.node).line + 1,
                last_line(&parsed, candidate.node),
            ),
        })
        .collect();
    Ok(found)
}

/// Whether a node that holds enough tokens is a fragment.
fn is_fragment(candidate: &Candidate, marks: &Marks) -> bool {
    !candidate.wrapper
        && !candidate.node.has_error()
        && !marks.dictated.contains(&candidate.node.id())
}

/// Whether a file's code is compared: every file but a test file, unless test files are included.
pub fn is_compared(file_name: &str, settings: &Settings) -> bool {
    settings.include_test_files || !is_test_file(file_name)
}

/// The line a node's last character is on, counted from 1.
fn last_line(parsed: &ParsedSource, node: Node) -> usize {
    let end = parsed.end_of(node);
    // A node that ends at the start of a line ends with the line break before it.
    if end.column == 0 && end.line > parsed.start_of(node).line {
        end.line
    } else {
        end.line + 1
    }
}

/// The nodes a walk has left and is still inside.
#[derive(Default)]
struct Walked<'tree> {
    /// Every node left so far that holds enough tokens, parents after their children.
    found: Vec<Candidate<'tree>>,
    /// The nodes entered and not yet left, outermost first.
    open: Vec<Open>,
}

impl<'tree> Walked<'tree> {
    /// Leave a node: count it in its parent, and list it when it holds enough tokens.
    fn leave(&mut self, node: Node<'tree>, marks: &Marks, min_tokens: usize) {
        let Some(left) = self.open.pop() else { return };
        let closed = left.close(node, marks, &self.found);
        let place = (closed.tokens >= min_tokens).then_some(self.found.len());
        if let Some(parent) = self.open.last_mut() {
            parent.count(&closed, place);
        }
        if place.is_some() {
            self.found.push(closed);
        }
    }
}

/// Every node under `root` that holds at least `min_tokens` tokens, parents after their children.
fn candidates<'tree>(root: Node<'tree>, marks: &Marks, min_tokens: usize) -> Vec<Candidate<'tree>> {
    let mut walked = Walked::default();
    let mut steps = walk(root);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) => {
                if marks.is_opaque(node) {
                    steps.skip_children();
                }
                walked.open.push(Open::of(node));
            }
            Step::Leave(node) => walked.leave(node, marks, min_tokens),
        }
    }
    walked.found
}
