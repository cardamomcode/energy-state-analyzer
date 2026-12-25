//! # Nesting
//!
//! Which groups lie inside the copies of larger ones, so that a copied function is reported
//! once and not once more for each statement in it.

use std::collections::BTreeMap;
use std::ops::Range;

use super::groups::Group;

/// A group that is not yet reported or left out.
pub(super) struct Pending {
    pub(super) group: Group,
    /// Whether the copies are known to share a pattern of names, and not only an outline.
    pub(super) compared: bool,
}

/// What can be said of a pending group, given the groups reported so far and the other pending
/// ones.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// Enough of its copies lie outside every larger group, reported or pending.
    Free,
    /// Too few of its copies lie outside the reported groups, whatever becomes of the pending.
    Nested,
    /// Some of its copies lie inside a larger pending group, which must be settled first.
    Waiting,
}

/// How many copies of a group must lie outside the copies of larger groups for it to be reported.
const LEAST_FREE_COPIES: usize = 2;

/// Who a span of a file belongs to: a reported group, or the pending group at this place.
type Owner = Option<usize>;

/// How many spans that enclose the current one are open, of each kind.
#[derive(Default)]
struct Enclosing {
    ends: Vec<(usize, Owner)>,
    reported: usize,
    pending: usize,
}

impl Enclosing {
    /// Forget the spans that end before `start`.
    fn close_before(&mut self, start: usize) {
        while let Some((_, owner)) = self.ends.pop_if(|(end, _)| *end <= start) {
            match owner {
                None => self.reported -= 1,
                Some(_) => self.pending -= 1,
            }
        }
    }

    fn open(&mut self, end: usize, owner: Owner) {
        match owner {
            None => self.reported += 1,
            Some(_) => self.pending += 1,
        }
        self.ends.push((end, owner));
    }
}

/// The spans of a group's copies, each with its file and the group's owner.
fn spans_of(
    group: &Group,
    owner: Owner,
) -> impl Iterator<Item = (&str, &Range<usize>, Owner)> + '_ {
    group
        .copies
        .iter()
        .map(move |copy| (copy.file.as_str(), &copy.span, owner))
}

/// The verdict on each pending group.
///
/// invariant: a span that encloses another belongs to a group of more tokens, because the
/// fragments of a file that nest differ in tokens (`fragments`).
pub(super) fn verdicts(pending: &[Pending], reported: &[Group]) -> Vec<Verdict> {
    let mut by_file: BTreeMap<&str, Vec<(&Range<usize>, Owner)>> = BTreeMap::new();
    let spans = reported
        .iter()
        .flat_map(|group| spans_of(group, None))
        .chain(
            pending
                .iter()
                .enumerate()
                .flat_map(|(place, pending)| spans_of(&pending.group, Some(place))),
        );
    for (file, span, owner) in spans {
        by_file.entry(file).or_default().push((span, owner));
    }
    // For each pending group: its copies outside every larger group, and outside the reported.
    let mut free = vec![0_usize; pending.len()];
    let mut unreported = vec![0_usize; pending.len()];
    for spans in by_file.values_mut() {
        // Outermost first: a span that starts where another does and ends later contains it.
        spans.sort_by(|(a, _), (b, _)| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
        let mut enclosing = Enclosing::default();
        for (span, owner) in spans.iter() {
            enclosing.close_before(span.start);
            if let Some(place) = owner {
                unreported[*place] += usize::from(enclosing.reported == 0);
                free[*place] += usize::from(enclosing.reported == 0 && enclosing.pending == 0);
            }
            enclosing.open(span.end, *owner);
        }
    }
    free.into_iter()
        .zip(unreported)
        .map(|(free, unreported)| {
            if free >= LEAST_FREE_COPIES {
                Verdict::Free
            } else if unreported < LEAST_FREE_COPIES {
                Verdict::Nested
            } else {
                Verdict::Waiting
            }
        })
        .collect()
}
