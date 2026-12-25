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

/// How a piece uses its names and literals, as read so far.
struct Uses<'source> {
    /// Where each distinct one is in `distinct`.
    places: HashMap<&'source [u16], usize>,
    /// Each distinct one once, in the order they first occur.
    distinct: Vec<&'source [u16]>,
    /// The order they are used in, each known by where it first occurs.
    pattern: Mixer,
}

impl<'source> Uses<'source> {
    fn none() -> Self {
        Self {
            places: HashMap::new(),
            distinct: Vec::new(),
            pattern: Mixer::START,
        }
    }

    /// Read the next name or literal.
    fn name(&mut self, text: &'source [u16]) {
        let place = *self.places.entry(text).or_insert_with(|| {
            self.distinct.push(text);
            self.distinct.len() - 1
        });
        self.pattern.add(place as u64);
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

/// The uses of names and literals in a piece, or `None` when no node lies in it.
///
/// invariant: a piece is a node or a run of statements, so it is read as every node that lies
/// inside its span, and no one node needs to span it.
fn uses_of<'source>(
    parsed: &'source ParsedSource,
    piece: &Range<usize>,
    marks: &Marks,
) -> Option<Uses<'source>> {
    let mut read = Uses::none();
    let mut any_inside = false;
    let mut steps = walk(smallest_around(parsed, piece));
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        match lies(&parsed.span_of(node), piece) {
            Lies::Around => continue,
            Lies::Outside => {
                steps.skip_children();
                continue;
            }
            Lies::Inside => any_inside = true,
        }
        if marks.left_out.contains(&node.id()) {
            steps.skip_children();
        } else if marks.is_name(node) {
            read.name(parsed.units_of(node));
            steps.skip_children();
        }
    }
    any_inside.then_some(read)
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

/// A file that is ready to be asked about its pieces: parsed, with its marks.
///
/// decision: a value the caller may keep, and not a function from text to answers. The groups
/// of a run are settled in rounds (`groups`), and a file that holds many copies is asked about
/// in several of them; parsing it each time costs more than the rest of a round.
pub struct Source {
    parsed: ParsedSource,
    marks: Marks,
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
        Ok(Self { parsed, marks })
    }

    /// The uses of each piece that spans one of `spans`. A span that is no piece of the file
    /// gets none.
    fn uses<T>(&self, spans: &[Range<usize>], read: impl Fn(Uses) -> T) -> Vec<Piece<T>> {
        spans
            .iter()
            .filter_map(|span| {
                let uses = uses_of(&self.parsed, span, &self.marks)?;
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
                .map(String::from_utf16_lossy)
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
