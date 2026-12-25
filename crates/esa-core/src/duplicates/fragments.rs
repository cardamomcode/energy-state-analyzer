//! # Fragments
//!
//! The pieces of one file that are large enough to compare, each with its shape.

use std::ops::Range;

use esa_grammars::{Grammar, Node, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use super::shape::{Shape, shape_of};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::adapter_for;
use crate::test_file::is_test_file;
use crate::traversal::{Step, walk};

/// One piece of a file that is large enough to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub shape: Shape,
    /// How many tokens the piece holds, comments left out.
    pub tokens: usize,
    /// The offsets the piece spans, in UTF-16 units from the start of the text.
    pub span: Range<usize>,
    /// The piece's first and last line, counted from 1.
    pub lines: (usize, usize),
}

/// A node that holds enough tokens to be a fragment, while the walk is still under way.
struct Candidate<'tree> {
    node: Node<'tree>,
    tokens: usize,
    /// Whether one child holds all of the node's tokens, so the node only wraps that child.
    wrapper: bool,
}

/// A node the walk has entered and not yet left.
#[derive(Default)]
struct Open {
    tokens: usize,
    /// The candidates among the node's children, by their place in the list of candidates.
    large_children: Vec<usize>,
}

impl Open {
    /// The node as a candidate, now that all its children are counted.
    fn close<'tree>(
        self,
        node: Node<'tree>,
        marks: &Marks,
        found: &[Candidate],
    ) -> Candidate<'tree> {
        let tokens = if marks.left_out.contains(&node.id()) {
            0
        } else if marks.is_name(node) || node.child_count() == 0 {
            1
        } else {
            self.tokens
        };
        let wrapper = self
            .large_children
            .iter()
            .any(|child| found[*child].tokens == tokens);
        Candidate {
            node,
            tokens,
            wrapper,
        }
    }

    /// Count a child that was just closed, which is listed at `place` when it is large enough.
    fn count(&mut self, child: &Candidate, place: Option<usize>) {
        self.tokens += child.tokens;
        self.large_children.extend(place);
    }
}

/// The fragments of one file.
///
/// invariant: a node that only wraps one child, adding no token, is no fragment of its own, so
/// of an expression and the statement that only wraps it, the expression is the fragment. The
/// same code then has the same shape as a statement and as a part of a larger expression, and
/// any fragment that lies inside another holds fewer tokens than it.
/// invariant: a comment is no token and no part of a shape, so commenting a copy does not hide
/// it.
/// decision: a piece that contains a syntax error is left out. Its tree is the parser's guess,
/// and two guesses that agree say nothing about the code.
/// decision: test code has no fragments unless the settings include test files: a test file
/// (`is_compared`), and a test scope inside another file. Tests repeat their arrangement on
/// purpose, and each case is clearer for being whole.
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
        .filter(|candidate| !candidate.wrapper && !candidate.node.has_error())
        .map(|candidate| Fragment {
            shape: shape_of(&parsed, candidate.node, &marks),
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

/// Every node under `root` that holds at least `min_tokens` tokens, parents after their children.
fn candidates<'tree>(root: Node<'tree>, marks: &Marks, min_tokens: usize) -> Vec<Candidate<'tree>> {
    let mut found: Vec<Candidate> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut steps = walk(root);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) => {
                if marks.is_opaque(node) {
                    steps.skip_children();
                }
                open.push(Open::default());
            }
            Step::Leave(node) => {
                let closed = open.pop().unwrap_or_default().close(node, marks, &found);
                let place = (closed.tokens >= min_tokens).then_some(found.len());
                if let Some(parent) = open.last_mut() {
                    parent.count(&closed, place);
                }
                if place.is_some() {
                    found.push(closed);
                }
            }
        }
    }
    found
}
