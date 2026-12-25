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
    /// Enough of its copies lie outside every group it could be inside, reported or pending.
    Free,
    /// Too few of its copies lie outside the reported groups, whatever becomes of the pending.
    Nested,
    /// Some of its copies lie inside a pending group before it, which must be settled first.
    Waiting,
}

/// How many copies of a group must lie outside the copies of larger groups for it to be reported.
const LEAST_FREE_COPIES: usize = 2;

/// Who a span of a file belongs to: a reported group, or the pending group at this place.
type Owner = Option<usize>;

/// The pending spans of a file that started at or before the one looked at, as what is needed
/// to say whether one of them holds it: for each end, the first pending group with a span that
/// reaches at least that far.
///
/// invariant: a span that reaches further is kept only when its group comes before those of
/// every span that reaches less far, so the groups are in the order of the ends.
#[derive(Default)]
struct Reaching {
    first_by_end: BTreeMap<usize, usize>,
}

impl Reaching {
    /// The first pending group with a span that reaches `end` or further.
    fn first_to(&self, end: usize) -> Option<usize> {
        self.first_by_end
            .range(end..)
            .next()
            .map(|(_, group)| *group)
    }

    /// Add a span of a pending group, by where it ends.
    fn add(&mut self, Reach { end, group }: Reach) {
        if self.first_to(end).is_some_and(|first| first <= group) {
            return;
        }
        // The spans that reach no further and belong to no earlier group say nothing more.
        while let Some((shorter, _)) = self
            .first_by_end
            .range(..=end)
            .next_back()
            .filter(|(_, other)| **other >= group)
        {
            let shorter = *shorter;
            self.first_by_end.remove(&shorter);
        }
        self.first_by_end.insert(end, group);
    }
}

/// A span of a pending group: where it ends, and the group's place among the pending.
struct Reach {
    end: usize,
    group: usize,
}

/// How many of each pending group's copies lie outside other groups.
struct Outside {
    /// Outside the reported groups and the pending groups before it.
    free: Vec<usize>,
    /// Outside the reported groups.
    unreported: Vec<usize>,
}

impl Outside {
    /// Count the copies in one file, whose spans are given with who they belong to.
    fn count(&mut self, mut spans: Vec<(&Range<usize>, Owner)>) {
        // A span that holds another comes before it: it starts no later, and of two that start
        // together it ends later, or is the same span and belongs to a group before.
        spans.sort_by(|(a, first), (b, second)| {
            (a.start.cmp(&b.start))
                .then(b.end.cmp(&a.end))
                .then(first.cmp(second))
        });
        let mut reported_to = 0_usize;
        let mut reaching = Reaching::default();
        for (span, owner) in spans {
            let Some(group) = owner else {
                reported_to = reported_to.max(span.end);
                continue;
            };
            let in_reported = reported_to >= span.end;
            let in_pending = reaching
                .first_to(span.end)
                .is_some_and(|first| first < group);
            self.unreported[group] += usize::from(!in_reported);
            self.free[group] += usize::from(!in_reported && !in_pending);
            reaching.add(Reach {
                end: span.end,
                group,
            });
        }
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

/// The verdict on each pending group, which are in the order they are settled in: the group
/// of more tokens first, and of two with as many, the one with more copies.
///
/// invariant: a copy lies inside another when the other's span holds all of its span. Two runs
/// of statements that share only some statements lie beside each other, and both can be
/// reported.
/// invariant: a pending group waits only for pending groups before it. A span that holds
/// another holds at least its tokens, so the first pending group waits for none and every round
/// settles it.
/// decision: of a block and the run of all its statements, which span the same text, the one
/// with more copies is settled first. The run also occurs where the block around it differs,
/// and reporting the block would hide those places.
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
    let mut outside = Outside {
        free: vec![0; pending.len()],
        unreported: vec![0; pending.len()],
    };
    for spans in by_file.into_values() {
        outside.count(spans);
    }
    let Outside { free, unreported } = outside;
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
