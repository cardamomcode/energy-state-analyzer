//! # Periods
//!
//! A run that repeats itself: in a table of a hundred like statements, the run of ten occurs
//! at ninety-one places, each a statement after the one before, and so does the run of any
//! other length. Such a run is one copy written many times, and is listed once.

use std::ops::Range;

use super::fragments::SHORTEST_RUN;
use super::runs::Repeat;

/// The longest period that is looked for, in statements.
///
/// tradeoff: a table whose rows are longer than this is read as any other text, and its runs
/// are listed at every length that fits. Looking for longer periods costs as much for every
/// run that has none.
const LONGEST_PERIOD: usize = 64;

/// The places of a text, for asking what occurs beside a run.
pub(super) struct Places<'text> {
    symbols: &'text [usize],
    /// The places in the order of what starts there.
    sorted: &'text [usize],
    /// Where each place is in that order.
    order: Vec<usize>,
}

impl<'text> Places<'text> {
    pub(super) fn of(symbols: &'text [usize], sorted: &'text [usize]) -> Self {
        let mut order = vec![0; sorted.len()];
        for (at, place) in sorted.iter().enumerate() {
            order[*place] = at;
        }
        Self {
            symbols,
            sorted,
            order,
        }
    }

    /// Whether a repeat occurs at a place.
    fn occurs(&self, repeat: &Repeat, place: Option<usize>) -> bool {
        place
            .and_then(|place| self.order.get(place))
            .is_some_and(|at| repeat.among.contains(at))
    }

    /// The period of a repeat that overlaps itself: the fewest statements between two of its
    /// places, when that is fewer than its length. A repeat whose places lie apart has none.
    ///
    /// decision: two of the places are asked what occurs beside them, not all. In a text that
    /// repeats itself every place but the last has the next one a period after it, and looking
    /// at all places of all repeats is the square of the text.
    fn period(&self, repeat: &Repeat) -> Option<usize> {
        let asked = [
            self.sorted[repeat.among.start],
            self.sorted[repeat.among.end - 1],
        ];
        (1..repeat.length.min(LONGEST_PERIOD + 1)).find(|period| {
            asked.iter().any(|place| {
                self.occurs(repeat, place.checked_add(*period))
                    || self.occurs(repeat, place.checked_sub(*period))
            })
        })
    }

    /// Whether a repeat with a period starts where the text begins to repeat itself: at one of
    /// its places the statement before is not the one a period later.
    fn leads(&self, repeat: &Repeat, period: usize) -> bool {
        self.sorted[repeat.among.clone()].iter().any(|place| {
            place
                .checked_sub(1)
                .is_none_or(|before| self.symbols[before] != self.symbols[before + period])
        })
    }

    /// A repeat as it is listed: as it is when it has no period, and else cut to as many
    /// periods as `periods_needed` says hold enough tokens, given the places of its first
    /// period, or not listed.
    ///
    /// invariant: a text that repeats itself is listed as one run, the fewest whole periods
    /// that are large enough, at the places from where the text begins to repeat. The longer
    /// runs of it are the same copies taken several at a time, and the runs that start inside
    /// a period are the same copies read from another statement.
    /// decision: one period that is one statement is no run. A statement that is large enough
    /// is a piece as a node, and is listed with every place it occurs in.
    pub(super) fn listed(
        &self,
        repeat: Repeat,
        periods_needed: impl Fn(Range<usize>) -> usize,
    ) -> Option<Repeat> {
        let Some(period) = self.period(&repeat) else {
            return Some(repeat);
        };
        let start = self.sorted[repeat.among.start];
        let length = period * periods_needed(start..start + period);
        // The repeat around this one occurs in more places, and is the one listed when it is
        // long enough.
        let is_listed = (SHORTEST_RUN..=repeat.length).contains(&length)
            && length > repeat.around
            && self.leads(&repeat, period);
        is_listed.then_some(Repeat { length, ..repeat })
    }
}
