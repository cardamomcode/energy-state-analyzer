//! # Rounds
//!
//! What one round of settling does with each pending group, and how many groups the next
//! round may ask about before their turn.

use super::groups::Group;
use super::nesting::{Pending, Verdict};

/// How many waiting groups a round asks about before the groups they wait for are settled.
#[derive(Clone, Copy, Default)]
pub(super) struct Ahead(usize);

/// One round: where each pending group went.
pub(super) struct Round {
    ahead: Ahead,
    /// How many more waiting groups may be asked about.
    left: usize,
    /// Whether a group was reported.
    reported: bool,
    /// The groups that wait for the next round.
    pub(super) waiting: Vec<Pending>,
    /// The groups whose copies are to be asked for their patterns of names.
    pub(super) asked: Vec<Group>,
}

impl Round {
    pub(super) fn of(ahead: Ahead) -> Self {
        Self {
            ahead,
            left: ahead.0,
            reported: false,
            waiting: Vec::new(),
            asked: Vec::new(),
        }
    }

    /// Whether one more waiting group may be asked about in this round.
    fn asks_early(&mut self) -> bool {
        let asks = self.left > 0;
        self.left = self.left.saturating_sub(1);
        asks
    }

    /// Put a pending group where its verdict sends it: nowhere, among the waiting or the
    /// asked, or in the report.
    ///
    /// invariant: a group is reported only when its copies are known to share a pattern, and
    /// asked about only when they are not.
    pub(super) fn settle(&mut self, settled: Pending, verdict: Verdict, reported: &mut Vec<Group>) {
        match (verdict, settled.compared) {
            (Verdict::Nested, _) => {}
            (Verdict::Waiting, false) if self.asks_early() => self.asked.push(settled.group),
            (Verdict::Waiting, _) => self.waiting.push(settled),
            (Verdict::Free, true) => {
                self.reported = true;
                reported.push(settled.group);
            }
            (Verdict::Free, false) => self.asked.push(settled.group),
        }
    }

    /// What the next round may ask ahead: nothing after a round that reported a group, since
    /// what waits may lie inside it, and else twice as much as this round, and at least one.
    pub(super) fn next(&self) -> Ahead {
        if self.reported {
            Ahead(0)
        } else {
            Ahead(self.ahead.0.saturating_mul(2).max(1))
        }
    }
}
