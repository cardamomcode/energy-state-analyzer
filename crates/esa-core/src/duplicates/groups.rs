//! # Groups
//!
//! The pieces of all files of a run that share a shape, and which of them are worth reporting.

use std::collections::BTreeMap;
use std::ops::Range;

use esa_grammars::Grammar;

use super::Settings;
use super::fragments::Fragment;
use super::shape::Shape;

/// The fragments of one file of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFragments {
    /// The path the report names the file by.
    pub file: String,
    pub grammar: Grammar,
    pub fragments: Vec<Fragment>,
}

/// One place a duplicated piece occurs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub file: String,
    pub lines: (usize, usize),
    pub span: Range<usize>,
}

/// A piece of code and every place it occurs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub tokens: usize,
    /// The copies in the order of their files, and within a file from the top.
    pub copies: Vec<Occurrence>,
}

impl Occurrence {
    /// What orders the copies of a report: the file, then where the copy starts.
    fn place(&self) -> (&str, usize, usize) {
        (&self.file, self.span.start, self.span.end)
    }
}

impl Group {
    /// How much code the group repeats: the tokens of every copy but one.
    pub fn repeated_tokens(&self) -> usize {
        self.tokens * (self.copies.len() - 1)
    }
}

/// Every shape of a run with the places it occurs in, each list in the order of a report.
///
/// invariant: pieces are compared within one grammar. Two languages that parse to the same
/// shape share no code.
fn groups_by_shape(files: &[FileFragments]) -> Vec<Group> {
    let mut by_shape: BTreeMap<(&str, Shape), Group> = BTreeMap::new();
    for file in files {
        for fragment in &file.fragments {
            by_shape
                .entry((file.grammar.language_id(), fragment.shape))
                .or_insert_with(|| Group {
                    tokens: fragment.tokens,
                    copies: Vec::new(),
                })
                .copies
                .push(Occurrence {
                    file: file.file.clone(),
                    lines: fragment.lines,
                    span: fragment.span.clone(),
                });
        }
    }
    by_shape
        .into_values()
        .map(|mut group| {
            group.copies.sort_by(|a, b| a.place().cmp(&b.place()));
            group
        })
        .collect()
}

/// The groups of at least `min_copies` copies, the one that repeats the most code first.
///
/// invariant: a group is left out when fewer than two of its copies lie outside the copies of
/// larger groups. When a whole function is copied, so is every statement in it, and only the
/// function is reported; one more occurrence of such a statement elsewhere is no group of its
/// own.
/// invariant: the order depends only on the copies, not on the fingerprints, so it is the same
/// on every platform and for every order of the files.
pub fn groups(files: &[FileFragments], settings: &Settings) -> Vec<Group> {
    let found: Vec<Group> = groups_by_shape(files)
        .into_iter()
        .filter(|group| group.copies.len() >= settings.min_copies)
        .collect();
    let nested = nested_groups(&found);
    let mut kept: Vec<Group> = found
        .into_iter()
        .zip(nested)
        .filter(|(_, nested)| !nested)
        .map(|(group, _)| group)
        .collect();
    kept.sort_by(|a, b| {
        b.repeated_tokens()
            .cmp(&a.repeated_tokens())
            .then_with(|| a.copies[0].place().cmp(&b.copies[0].place()))
    });
    kept
}

/// How many copies of a group must lie outside the copies of larger groups for it to be reported.
const LEAST_FREE_COPIES: usize = 2;

/// For each group, whether fewer than two of its copies lie outside the copies of other groups.
fn nested_groups(groups: &[Group]) -> Vec<bool> {
    let mut by_file: BTreeMap<&str, Vec<(Range<usize>, usize)>> = BTreeMap::new();
    for (index, group) in groups.iter().enumerate() {
        for copy in &group.copies {
            by_file
                .entry(&copy.file)
                .or_default()
                .push((copy.span.clone(), index));
        }
    }
    let mut free = vec![0_usize; groups.len()];
    for spans in by_file.values_mut() {
        // Outermost first: a span that starts where another does and ends later contains it.
        spans.sort_by(|(a, _), (b, _)| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
        let mut enclosing: Vec<usize> = Vec::new();
        for (span, group) in spans.iter() {
            while enclosing.last().is_some_and(|end| *end <= span.start) {
                enclosing.pop();
            }
            if enclosing.is_empty() {
                free[*group] += 1;
            }
            enclosing.push(span.end);
        }
    }
    free.into_iter()
        .map(|free| free < LEAST_FREE_COPIES)
        .collect()
}
