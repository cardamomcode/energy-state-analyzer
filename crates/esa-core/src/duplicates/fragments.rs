//! # Fragments
//!
//! The pieces of one file that are large enough to compare, each with its outline.

use std::collections::VecDeque;
use std::ops::Range;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use super::shape::{Outline, Shape};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::{LanguageAdapter, adapter_for};
use crate::test_file::is_test_file;
use crate::traversal::{Step, walk};

/// One piece of a file that is large enough to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The piece's outline (`shape`): what it shares with every piece that could be a copy.
    pub outline: Shape,
    /// How many tokens the piece holds that someone chose: comments left out, and what is
    /// dictated (`dictated`), such as the signature of a function in it.
    pub tokens: usize,
    /// The offsets the piece spans, in UTF-16 units from the start of the text.
    pub span: Range<usize>,
    /// The piece's first and last line, counted from 1.
    pub lines: (usize, usize),
}

/// The pieces of one file: its nodes that are large enough to compare, and its lists of
/// statements, in which a run of several can be a copy where no single node is (`runs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pieces {
    /// Every node that holds enough tokens.
    pub nodes: Vec<Fragment>,
    /// Every list of two or more statements, each statement as a piece whatever its size.
    pub lists: Vec<Vec<Fragment>>,
}

/// The statements of a list the walk is inside, in their order.
///
/// invariant: a list is the statements of a block or the links of a chain. A chain is how a grammar without blocks writes a sequence, each link holding the
/// rest: `a; b; c` is `a` and the chain `b; c`. The chains directly inside a chain are read as
/// one list, so that `b; c` after `a` is the same run as `b; c` after anything else.
/// decision: the items of a file are no list. What follows what at the top of a file is a row
/// of declarations, `mod a; mod b;` or a type and its `impl`s, and two files that declare
/// alike have not written the same code twice.
/// invariant: a statement is a named child that holds a token. Braces and separators are
/// between statements, and a comment or an import is none.
struct Listing {
    statements: VecDeque<Fragment>,
    /// Whether the list is the links of a chain.
    chain: bool,
}

impl Listing {
    /// The list a node starts, when it starts one.
    fn of(node: Node, language: &LanguageAdapter) -> Option<Self> {
        let kind = node.kind_name();
        let chain = language.arm_syntax.chains.contains(&kind);
        (chain || language.kinds.block == Some(kind)).then(|| Self {
            statements: VecDeque::new(),
            chain,
        })
    }

    /// Add the statements of a chain that is the next link of this one.
    ///
    /// decision: the shorter list is moved into the longer. A chain of a thousand links is a
    /// thousand lists inside each other, and copying the rest at each link is its square.
    fn join(&mut self, mut rest: VecDeque<Fragment>) {
        if self.statements.len() < rest.len() {
            for statement in self.statements.drain(..).rev() {
                rest.push_front(statement);
            }
            self.statements = rest;
        } else {
            self.statements.extend(rest);
        }
    }

    /// The statements read so far as a list, when there are enough to hold a run.
    fn finished(&mut self) -> Option<Vec<Fragment>> {
        let statements: Vec<Fragment> = self.statements.drain(..).collect();
        (statements.len() >= SHORTEST_RUN).then_some(statements)
    }
}

/// How many statements make a run. One statement is a node, which is compared as it is.
pub(super) const SHORTEST_RUN: usize = 2;

/// A node the walk has left: what it holds, for its parent and for the list of fragments.
struct Candidate<'tree> {
    node: Node<'tree>,
    /// Every token the node holds, which says whether it is a part of an outline at all.
    tokens: usize,
    /// The tokens that are not dictated: the size the node is compared by.
    chosen: usize,
    outline: Shape,
    /// Whether one child holds all of the node's chosen tokens, so the node only wraps that
    /// child.
    wrapper: bool,
}

/// A node the walk has entered and not yet left.
struct Open {
    tokens: usize,
    chosen: usize,
    outline: Outline,
    /// The candidates among the node's children, by their place in the list of candidates.
    large_children: Vec<usize>,
    /// The node's statements, when it is a list of them.
    listing: Option<Listing>,
}

impl Open {
    fn of(node: Node, language: &LanguageAdapter) -> Self {
        Self {
            tokens: 0,
            chosen: 0,
            outline: Outline::of_kind(node.kind_id()),
            large_children: Vec::new(),
            listing: Listing::of(node, language),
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
        // A token of its own is chosen unless it is dictated.
        let own = usize::from(!marks.dictated.contains(&node.id()));
        let (tokens, chosen, outline) = if marks.left_out.contains(&node.id()) {
            (0, 0, Outline::of_token(kind))
        } else if marks.is_name(node) {
            (1, own, Outline::of_name(kind))
        } else if node.child_count() == 0 {
            (1, own, Outline::of_token(kind))
        } else {
            (self.tokens, self.chosen, self.outline.closed())
        };
        let wrapper = self
            .large_children
            .iter()
            .any(|child| found[*child].chosen == chosen);
        Candidate {
            node,
            tokens,
            chosen,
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
            self.chosen += child.chosen;
            self.outline.child(child.outline);
        }
        self.large_children.extend(place);
    }
}

/// The pieces of one file.
///
/// invariant: a node that only wraps one child, adding no chosen token, is no fragment of its
/// own, so of an expression and the statement that only wraps it, the expression is the
/// fragment. The same code then has the same shape as a statement and as a part of a larger
/// expression, and any fragment that lies inside another holds fewer tokens than it.
/// invariant: what is dictated is in the outline of the pieces around it and adds nothing to
/// their size. A function is as large as its body, however long its signature, so a row of
/// one-line functions that take the same parameters is not a row of copies.
/// decision: a function whose signature is all it adds to its body is therefore no fragment,
/// and its body is. Functions that do the same work under different signatures are then one
/// group, and the lines of a copy are those of the body.
/// invariant: a comment is no token and no part of an outline, so commenting a copy does not
/// hide it.
/// invariant: the cost is one walk of the file, however deeply its tree nests.
/// decision: a piece that contains a syntax error is left out. Its tree is the parser's guess,
/// and two guesses that agree say nothing about the code. A list ends at such a statement and
/// another starts after it.
/// decision: test code has no fragments unless the settings include test files: a test file
/// (`is_compared`), and a test scope inside another file. Tests repeat their arrangement on
/// purpose, and each case is clearer for being whole.
/// decision: what is dictated is no fragment (`dictated`): the signature of a function, and
/// the `impl` of a trait with its methods. A body is a fragment as any other code is.
/// decision: an import is no token either. Files that use the same things import the same
/// things, and that is not a decision written twice.
pub fn fragments(
    file: SourceFile,
    grammar: Grammar,
    settings: &Settings,
) -> Result<Pieces, AnalysisError> {
    if !is_compared(file.name, settings) {
        return Ok(Pieces::default());
    }
    // decision: macro bodies stay tokens here. Reading them blanks the macro's name, and
    // `assert!(x)` and `format!(x)` would be the same code.
    let parsed = ParsedSource::parse(grammar, file.text).map_err(AnalysisError::Parse)?;
    let language = adapter_for(grammar);
    let marks = marks(&parsed, language, settings);
    let reading = Reading {
        parsed: &parsed,
        language,
        marks: &marks,
        min_tokens: settings.min_tokens,
    };
    let walked = reading.walk();
    let nodes = walked
        .found
        .iter()
        .filter(|candidate| is_fragment(candidate, &marks))
        .map(|candidate| reading.fragment(candidate))
        .collect();
    Ok(Pieces {
        nodes,
        lists: walked.lists,
    })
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

/// What a walk of a file reads its nodes with.
struct Reading<'file> {
    parsed: &'file ParsedSource,
    language: &'static LanguageAdapter,
    marks: &'file Marks,
    min_tokens: usize,
}

impl<'file> Reading<'file> {
    /// A node as a piece.
    fn fragment(&self, candidate: &Candidate) -> Fragment {
        Fragment {
            outline: candidate.outline,
            tokens: candidate.chosen,
            span: self.parsed.span_of(candidate.node),
            lines: (
                self.parsed.start_of(candidate.node).line + 1,
                last_line(self.parsed, candidate.node),
            ),
        }
    }

    /// Walk the file: every node that holds at least `min_tokens` tokens, parents after their
    /// children, and every list of statements.
    fn walk(&self) -> Walked<'file> {
        let mut walked = Walked::default();
        let mut steps = walk(self.parsed.tree().root_node());
        while let Some(step) = steps.next() {
            match step {
                Step::Enter(node) => {
                    if self.marks.is_opaque(node) {
                        steps.skip_children();
                    }
                    walked.open.push(Open::of(node, self.language));
                }
                Step::Leave(node) => walked.leave(node, self),
            }
        }
        walked
    }
}

/// The nodes a walk has left and is still inside.
#[derive(Default)]
struct Walked<'tree> {
    /// Every node left so far that holds enough tokens, parents after their children.
    found: Vec<Candidate<'tree>>,
    /// Every list of statements left so far.
    lists: Vec<Vec<Fragment>>,
    /// The nodes entered and not yet left, outermost first.
    open: Vec<Open>,
}

impl<'tree> Walked<'tree> {
    /// Leave a node: count it in its parent, and list it when it holds enough tokens.
    fn leave(&mut self, node: Node<'tree>, reading: &Reading) {
        let Some(mut left) = self.open.pop() else {
            return;
        };
        let listing = left.listing.take();
        let closed = left.close(node, reading.marks, &self.found);
        let place = (closed.chosen >= reading.min_tokens).then_some(self.found.len());
        if let Some(parent) = self.open.last_mut() {
            parent.count(&closed, place);
        }
        self.list(listing, &closed, reading);
        if place.is_some() {
            self.found.push(closed);
        }
    }

    /// Put a node that was left, and the list it held, where they belong: the node is a
    /// statement of the list around it, unless it is the next link of that chain, and its own
    /// list is finished unless the chain around it goes on with it.
    fn list(&mut self, listing: Option<Listing>, closed: &Candidate, reading: &Reading) {
        let around = self.open.last_mut().and_then(|open| open.listing.as_mut());
        let finished = match (around, listing) {
            (Some(around), Some(link)) if around.chain && link.chain => {
                around.join(link.statements);
                return;
            }
            (Some(around), listing) => {
                let ended = Self::statement(around, closed, reading);
                [ended, listing.and_then(|mut listing| listing.finished())]
            }
            (None, listing) => [None, listing.and_then(|mut listing| listing.finished())],
        };
        self.lists.extend(finished.into_iter().flatten());
    }

    /// Add a node to the list around it when it is a statement. A statement with a syntax
    /// error ends the list instead, and the list so far is returned.
    fn statement(
        around: &mut Listing,
        closed: &Candidate,
        reading: &Reading,
    ) -> Option<Vec<Fragment>> {
        if !closed.node.is_named() || closed.tokens == 0 {
            return None;
        }
        if closed.node.has_error() {
            return around.finished();
        }
        around.statements.push_back(reading.fragment(closed));
        None
    }
}
