//! # Names
//!
//! What the copies of one group call things, and where they disagree.

use std::ops::Range;

use esa_grammars::{Grammar, Node, ParsedSource};

use super::Settings;
use super::marks::{Marks, marks};
use crate::analyze::{AnalysisError, SourceFile};
use crate::languages::adapter_for;
use crate::traversal::{Step, walk};

/// What one piece of a file calls things.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceNames {
    /// The offsets the piece spans, as in its `Fragment`.
    pub span: Range<usize>,
    /// Each distinct name and literal once, in the order they first occur.
    pub names: Vec<String>,
}

/// The names and literals of each piece of a file that spans one of `spans`: each distinct one
/// once, in the order they first occur. A span that is no piece of the file gets no list.
///
/// invariant: with the settings `fragments` was given, what it left out is left out here, so
/// the copies of one group have lists of the same length.
pub fn names_in(
    file: SourceFile,
    grammar: Grammar,
    settings: &Settings,
    spans: &[Range<usize>],
) -> Result<Vec<PieceNames>, AnalysisError> {
    let parsed = ParsedSource::parse(grammar, file.text).map_err(AnalysisError::Parse)?;
    let marks = marks(&parsed, adapter_for(grammar), settings);
    let mut found: Vec<PieceNames> = Vec::new();
    for step in walk(parsed.tree().root_node()) {
        let Step::Enter(node) = step else { continue };
        let span = parsed.span_of(node);
        // Nodes that span the same text hold the same names, so the first one answers.
        if spans.contains(&span) && found.iter().all(|seen| seen.span != span) {
            let names = names_of(&parsed, node, &marks);
            found.push(PieceNames { span, names });
        }
    }
    Ok(found)
}

/// The distinct names and literals under `root`, in the order they first occur.
fn names_of(parsed: &ParsedSource, root: Node, marks: &Marks) -> Vec<String> {
    let mut seen: Vec<&[u16]> = Vec::new();
    let mut steps = walk(root);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) if marks.left_out.contains(&node.id()) => steps.skip_children(),
            Step::Enter(node) if marks.is_name(node) => {
                if !seen.contains(&parsed.units_of(node)) {
                    seen.push(parsed.units_of(node));
                }
                steps.skip_children();
            }
            _ => {}
        }
    }
    seen.into_iter().map(String::from_utf16_lossy).collect()
}

/// Where the copies of one group disagree: for each name that is not the same in every copy,
/// what each copy calls it, in the order of the copies.
///
/// invariant: copies of one shape have the same number of names, so the lists are compared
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
