//! # Names
//!
//! How a piece of code uses its names: the pattern that decides whether two pieces of one
//! outline are copies, and the names themselves, which say where the copies of a group disagree.

use std::collections::HashMap;
use std::ops::Range;

use esa_grammars::{Grammar, Node, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use super::shape::{Mixer, Shape};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::adapter_for;
use crate::traversal::{Step, children, walk};

/// Something read from one piece of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece<T> {
    /// The offsets the piece spans, as in its `Fragment`.
    pub span: Range<usize>,
    pub value: T,
}

/// One use of a name or literal in a file.
struct Use {
    /// The offsets the name spans, in UTF-16 units from the start of the text.
    span: Range<usize>,
    /// Which of the file's distinct names it is, by its place in `Source::texts`.
    name: usize,
}

/// How a piece uses its names and literals.
struct Uses {
    /// Each distinct one once, in the order they first occur, as in `Use::name`.
    distinct: Vec<usize>,
    /// The order they are used in, each known by where it first occurs.
    pattern: Mixer,
}

/// Where each distinct name of a file first occurs in the piece that is being read, by
/// `Use::name`: its place among the piece's distinct names, or `UNUSED`.
///
/// decision: one list for all pieces of a call, and no map for each piece. A piece is read
/// once for every piece around it that shares only an outline, and finding a name in a map
/// costs more than the rest of reading it.
struct FirstUses(Vec<usize>);

/// The place of a name the piece has not used.
const UNUSED: usize = usize::MAX;

impl FirstUses {
    /// Read some uses as one piece, and forget them again.
    fn read<'file>(&mut self, uses: impl Iterator<Item = &'file Use>) -> Uses {
        let mut distinct: Vec<usize> = Vec::new();
        let mut pattern = Mixer::START;
        for used in uses {
            let place = &mut self.0[used.name];
            if *place == UNUSED {
                *place = distinct.len();
                distinct.push(used.name);
            }
            pattern.add(*place as u64);
        }
        for name in &distinct {
            self.0[*name] = UNUSED;
        }
        Uses { distinct, pattern }
    }
}

/// Where a node lies with respect to a piece.
enum Lies {
    /// All of the node is in the piece.
    Inside,
    /// None of the node is in the piece.
    Outside,
    /// The node holds some or all of the piece, and more.
    Around,
}

fn lies(node: &Range<usize>, piece: &Range<usize>) -> Lies {
    if node.start >= piece.start && node.end <= piece.end {
        Lies::Inside
    } else if node.end <= piece.start || node.start >= piece.end {
        Lies::Outside
    } else {
        Lies::Around
    }
}

/// Whether some node of a file lies inside a piece.
fn holds_a_node(parsed: &ParsedSource, piece: &Range<usize>) -> bool {
    let mut steps = walk(smallest_around(parsed, piece));
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        match lies(&parsed.span_of(node), piece) {
            Lies::Around => {}
            Lies::Outside => steps.skip_children(),
            Lies::Inside => return true,
        }
    }
    false
}

/// Every use of a name or literal in a file, in the order of the text, and the distinct texts
/// they have.
fn uses_in(parsed: &ParsedSource, marks: &Marks) -> (Vec<Use>, Vec<String>) {
    let mut known: HashMap<&[u16], usize> = HashMap::new();
    let mut uses = Vec::new();
    let mut steps = walk(parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if marks.left_out.contains(&node.id()) {
            steps.skip_children();
        } else if marks.is_name(node) {
            let next = known.len();
            uses.push(Use {
                span: parsed.span_of(node),
                name: *known.entry(parsed.units_of(node)).or_insert(next),
            });
            steps.skip_children();
        }
    }
    let mut texts = vec![String::new(); known.len()];
    for (units, name) in known {
        texts[name] = String::from_utf16_lossy(units);
    }
    (uses, texts)
}

/// The smallest node that holds all of a piece, so that reading the piece does not walk the
/// file.
fn smallest_around<'tree>(parsed: &'tree ParsedSource, piece: &Range<usize>) -> Node<'tree> {
    let mut around = parsed.tree().root_node();
    while let Some(child) = children(around).into_iter().find(|child| {
        let span = parsed.span_of(*child);
        span.start <= piece.start && span.end >= piece.end
    }) {
        around = child;
    }
    around
}

/// A file that is ready to be asked about its pieces: parsed, with its names.
///
/// decision: a value the caller may keep, and not a function from text to answers. The groups
/// of a run are settled in rounds (`groups`), and a file that holds many copies is asked about
/// in several of them; parsing it each time costs more than the rest of a round.
/// decision: the names are read once, when the file is parsed, and a piece is read as the
/// names that lie in it. Pieces lie inside each other, a chain of a thousand `else if` a
/// thousand deep, and walking the tree of each is the square of the file many times over.
pub struct Source {
    parsed: ParsedSource,
    /// Every use of a name or literal, in the order of the text. No two overlap.
    uses: Vec<Use>,
    /// The text of each distinct name, by `Use::name`.
    texts: Vec<String>,
}

impl Source {
    /// Parse a file.
    ///
    /// invariant: with the settings `fragments` was given, what it left out is left out here,
    /// so a piece has the names its outline was built from.
    pub fn read(
        file: SourceFile,
        grammar: Grammar,
        settings: &Settings,
    ) -> Result<Self, AnalysisError> {
        let parsed = ParsedSource::parse(grammar, file.text).map_err(AnalysisError::Parse)?;
        let marks = marks(&parsed, adapter_for(grammar), settings);
        let (uses, texts) = uses_in(&parsed, &marks);
        Ok(Self {
            parsed,
            uses,
            texts,
        })
    }

    /// The uses of names and literals in a piece, or `None` when no node lies in it.
    ///
    /// invariant: a piece is a node or a run of statements, so it is read as every name that
    /// lies inside its span, and no one node needs to span it.
    fn uses_of(&self, piece: &Range<usize>, first_uses: &mut FirstUses) -> Option<Uses> {
        let first = self
            .uses
            .partition_point(|used| used.span.start < piece.start);
        let inside = self.uses[first..]
            .iter()
            .take_while(|used| used.span.end <= piece.end);
        let read = first_uses.read(inside);
        // A piece without a name is rare, and only then is the tree asked whether it is one.
        (!read.distinct.is_empty() || holds_a_node(&self.parsed, piece)).then_some(read)
    }

    /// The uses of each piece that spans one of `spans`. A span that is no piece of the file
    /// gets none.
    fn uses<T>(&self, spans: &[Range<usize>], read: impl Fn(Uses) -> T) -> Vec<Piece<T>> {
        let mut first_uses = FirstUses(vec![UNUSED; self.texts.len()]);
        spans
            .iter()
            .filter_map(|span| {
                let uses = self.uses_of(span, &mut first_uses)?;
                Some(Piece {
                    span: span.clone(),
                    value: read(uses),
                })
            })
            .collect()
    }

    /// The pattern of names of each piece that spans one of `spans`: equal for two pieces of
    /// one outline exactly when they are copies.
    ///
    /// invariant: `a = b + b` and `x = y + y` have the same pattern, and `x = y + z` has
    /// another. A name is known by where it first occurs in the piece, so a piece that uses one
    /// name twice does not match a piece that uses two.
    pub fn patterns(&self, spans: &[Range<usize>]) -> Vec<Piece<Shape>> {
        self.uses(spans, |uses| uses.pattern.shape())
    }

    /// The names and literals of each piece that spans one of `spans`: each distinct one once,
    /// in the order they first occur.
    ///
    /// invariant: the copies of one group have lists of the same length.
    pub fn names(&self, spans: &[Range<usize>]) -> Vec<Piece<Vec<String>>> {
        self.uses(spans, |uses| {
            uses.distinct
                .into_iter()
                .map(|name| self.texts[name].clone())
                .collect()
        })
    }
}

/// Where the copies of one group disagree: for each name that is not the same in every copy,
/// what each copy calls it, in the order of the copies.
///
/// invariant: copies of one group have the same number of names, so the lists are compared
/// place by place. Lists of different lengths are compared up to the shortest.
pub fn differences(names: &[Vec<String>]) -> Vec<Vec<String>> {
    let places = names.iter().map(Vec::len).min().unwrap_or(0);
    (0..places)
        .map(|place| {
            names
                .iter()
                .map(|list| list[place].clone())
                .collect::<Vec<_>>()
        })
        .filter(|values| values.iter().any(|value| *value != values[0]))
        .collect()
}
