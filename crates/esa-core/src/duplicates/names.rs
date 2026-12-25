//! # Names
//!
//! How a piece of code uses its names: the pattern that decides whether two pieces of one
//! outline are copies, and the names themselves, which say where the copies of a group disagree.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use esa_grammars::{Grammar, Node, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use super::shape::{Mixer, Shape};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::adapter_for;
use crate::traversal::{Step, walk};

/// Something read from one piece of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece<T> {
    /// The offsets the piece spans, as in its `Fragment`.
    pub span: Range<usize>,
    pub value: T,
}

/// How a piece uses its names and literals.
struct Uses<'source> {
    /// Each distinct one once, in the order they first occur.
    distinct: Vec<&'source [u16]>,
    /// The fingerprint of the order they are used in, each known by where it first occurs.
    pattern: Shape,
}

/// The uses of names and literals under `root`.
fn uses_of<'source>(parsed: &'source ParsedSource, root: Node, marks: &Marks) -> Uses<'source> {
    let mut places: HashMap<&[u16], usize> = HashMap::new();
    let mut distinct: Vec<&[u16]> = Vec::new();
    let mut pattern = Mixer::START;
    let mut steps = walk(root);
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if marks.left_out.contains(&node.id()) {
            steps.skip_children();
        } else if marks.is_name(node) {
            let text = parsed.units_of(node);
            let place = *places.entry(text).or_insert_with(|| {
                distinct.push(text);
                distinct.len() - 1
            });
            pattern.add(place as u64);
            steps.skip_children();
        }
    }
    Uses {
        distinct,
        pattern: pattern.shape(),
    }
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
        let mut wanted: HashSet<(usize, usize)> =
            spans.iter().map(|span| (span.start, span.end)).collect();
        let mut found: Vec<Piece<T>> = Vec::new();
        for step in walk(self.parsed.tree().root_node()) {
            let Step::Enter(node) = step else { continue };
            let span = self.parsed.span_of(node);
            // Nodes that span the same text hold the same names, so the first one answers.
            if wanted.remove(&(span.start, span.end)) {
                found.push(Piece {
                    span,
                    value: read(uses_of(&self.parsed, node, &self.marks)),
                });
            }
        }
        found
    }

    /// The pattern of names of each piece that spans one of `spans`: equal for two pieces of
    /// one outline exactly when they are copies.
    ///
    /// invariant: `a = b + b` and `x = y + y` have the same pattern, and `x = y + z` has
    /// another. A name is known by where it first occurs in the piece, so a piece that uses one
    /// name twice does not match a piece that uses two.
    pub fn patterns(&self, spans: &[Range<usize>]) -> Vec<Piece<Shape>> {
        self.uses(spans, |uses| uses.pattern)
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
