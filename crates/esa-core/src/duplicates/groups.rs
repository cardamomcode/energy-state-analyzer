//! # Groups
//!
//! The pieces of all files of a run that are copies of each other, and which of them are worth
//! reporting.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::mem;
use std::ops::Range;

use esa_grammars::Grammar;

use super::Settings;
use super::fragments::Pieces;
use super::nesting::{Pending, verdicts};
use super::rounds::{Ahead, Round};
use super::runs::run_groups;
use super::shape::Shape;

/// The fragments of one file of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFragments {
    /// The path the report names the file by.
    pub file: String,
    pub grammar: Grammar,
    pub fragments: Pieces,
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
    pub(super) fn place(&self) -> (&str, usize, usize) {
        (&self.file, self.span.start, self.span.end)
    }
}

impl Group {
    /// How much code the group repeats: the tokens of every copy but one.
    pub fn repeated_tokens(&self) -> usize {
        self.tokens * (self.copies.len() - 1)
    }

    /// The group with its copies in the order of a report.
    fn in_report_order(mut self) -> Self {
        self.copies.sort_by(|a, b| a.place().cmp(&b.place()));
        self
    }

    /// Whether this group is settled before another (`nesting::verdicts`): more tokens first,
    /// then more copies, then the order of a report, so that it is the same for every order of
    /// the files.
    fn settled_before(&self, other: &Self) -> Ordering {
        (other.tokens.cmp(&self.tokens))
            .then(other.copies.len().cmp(&self.copies.len()))
            .then_with(|| self.copies[0].place().cmp(&other.copies[0].place()))
    }
}

/// Every outline of a run that occurs in at least `min_copies` places, with those places in
/// the order of a report.
///
/// invariant: pieces are compared within one grammar. Two languages that parse to the same
/// outline share no code.
fn groups_by_outline(files: &[FileFragments], min_copies: usize) -> Vec<Group> {
    let mut by_outline: BTreeMap<(&str, Shape), Group> = BTreeMap::new();
    for file in files {
        for fragment in &file.fragments.nodes {
            by_outline
                .entry((file.grammar.language_id(), fragment.outline))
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
    by_outline
        .into_values()
        .filter(|group| group.copies.len() >= min_copies)
        .map(Group::in_report_order)
        .collect()
}

/// The groups among pieces of one outline: those that also share a pattern of names, where
/// `patterns` holds the pattern of each piece in their order, or `None` for a piece that is no
/// longer there.
fn groups_by_pattern(group: Group, patterns: Vec<Option<Shape>>, min_copies: usize) -> Vec<Group> {
    let mut by_pattern: BTreeMap<Shape, Vec<Occurrence>> = BTreeMap::new();
    for (copy, pattern) in group.copies.into_iter().zip(patterns) {
        if let Some(pattern) = pattern {
            by_pattern.entry(pattern).or_default().push(copy);
        }
    }
    by_pattern
        .into_values()
        .filter(|copies| copies.len() >= min_copies)
        .map(|copies| Group {
            tokens: group.tokens,
            copies,
        })
        .collect()
}

/// The groups among the copies of some groups of one outline each: the pending groups whose
/// copies also share a pattern of names, as `patterns` gives them (`groups`).
fn compared<E>(
    asked: Vec<Group>,
    min_copies: usize,
    patterns: &mut impl FnMut(&[Occurrence]) -> Result<Vec<Option<Shape>>, E>,
) -> Result<Vec<Pending>, E> {
    let wanted: Vec<Occurrence> = asked
        .iter()
        .flat_map(|group| group.copies.iter().cloned())
        .collect();
    let mut answers = patterns(&wanted)?.into_iter();
    Ok(asked
        .into_iter()
        .flat_map(|group| {
            let patterns: Vec<Option<Shape>> = answers.by_ref().take(group.copies.len()).collect();
            groups_by_pattern(group, patterns, min_copies)
        })
        .map(|group| Pending {
            group,
            compared: true,
        })
        .collect())
}

/// The groups of at least `min_copies` copies, the one that repeats the most code first.
/// `patterns` is asked for the pattern of names of each piece it is given
/// (`names::Source::patterns`), in their order, with `None` for a piece that is no longer there.
///
/// invariant: a group is left out when fewer than two of its copies lie outside the copies of
/// the larger groups that are reported. When a whole function is copied, so is every statement
/// in it, and only the function is reported; one more occurrence of such a statement elsewhere
/// is no group of its own. A group that is left out hides nothing: a copy inside it is outside
/// every reported group unless a reported copy encloses it too.
/// invariant: the order depends only on the copies, not on the fingerprints, so it is the same
/// on every platform and for every order of the files.
/// decision: the largest pieces are settled first, and a piece inside a reported copy is not
/// asked about. Asking for the pattern of every piece that shares an outline would read each
/// statement of a copied file once for every piece around it.
/// decision: after a round that reports nothing, pieces that wait for a pending group are
/// asked about as well, twice as many after each such round (`rounds`). Pieces that lie inside
/// each other and share only an outline, as the links of a long `else if` chain do, are
/// otherwise settled one in a round, and every round looks at every pending group.
/// invariant: asking about a piece early changes no answer. Its copies that share a pattern
/// take its place among the pending, and they lie where it lay, so what waits for it waits
/// for them, and where it would have been left out so are they.
/// invariant: every round settles at least the pending group of the most tokens, which no
/// pending group can enclose, so the rounds end.
pub fn groups<E>(
    files: &[FileFragments],
    settings: &Settings,
    mut patterns: impl FnMut(&[Occurrence]) -> Result<Vec<Option<Shape>>, E>,
) -> Result<Vec<Group>, E> {
    let mut pending: Vec<Pending> = groups_by_outline(files, settings.min_copies)
        .into_iter()
        .chain(
            run_groups(files, settings)
                .into_iter()
                .map(Group::in_report_order),
        )
        .map(|group| Pending {
            group,
            compared: false,
        })
        .collect();
    let mut reported: Vec<Group> = Vec::new();
    let mut ahead = Ahead::default();
    while !pending.is_empty() {
        pending.sort_by(|a, b| a.group.settled_before(&b.group));
        let verdicts = verdicts(&pending, &reported);
        let mut round = Round::of(ahead);
        for (settled, verdict) in mem::take(&mut pending).into_iter().zip(verdicts) {
            round.settle(settled, verdict, &mut reported);
        }
        ahead = round.next();
        pending = round.waiting;
        pending.extend(compared(round.asked, settings.min_copies, &mut patterns)?);
    }
    reported.sort_by(|a, b| {
        b.repeated_tokens()
            .cmp(&a.repeated_tokens())
            .then_with(|| a.copies[0].place().cmp(&b.copies[0].place()))
    });
    Ok(reported)
}
