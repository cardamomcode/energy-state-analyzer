//! # Duplicates
//!
//! Code that is written more than once: pieces of syntax tree that have the same shape in
//! several places and differ only in the names and literals they use. Unlike a rule, this reads
//! every file of a run together, so it is a mode of its own and adds nothing to a file's score.
//!
//! A piece is a node of the tree, or a run of statements: several that follow each other in a
//! block, which can be a copy where the block and each statement alone are not.
//!
//! Reading path: `shape`, `marks`, and `dictated` (what makes two pieces the same code) →
//! `fragments` (the nodes and the lists of statements of one file, each with its outline) →
//! `runs` and `periods` (the runs that repeat) → `names` (how a piece uses its names) → `groups`, `nesting`, and `rounds`
//! (the pieces of all files that are copies of each other, and which of those to report) →
//! `compare` (a whole comparison, for a host) → `report::duplicates` (printing).

mod compare;
mod dictated;
mod fragments;
mod groups;
mod marks;
mod names;
mod nesting;
mod periods;
mod rounds;
mod runs;
mod shape;
// No test is written in Erlang, so a build that holds only that has none.
#[cfg(all(
    test,
    any(
        feature = "cpp",
        feature = "csharp",
        feature = "fsharp",
        feature = "kotlin",
        feature = "python",
        feature = "rust",
        feature = "typescript"
    )
))]
mod tests;

pub use compare::{CompareError, Described, Found, compare};
pub use fragments::{Fragment, Pieces, fragments, is_compared};
pub use groups::{FileFragments, Group, Occurrence, groups};
pub use names::{Piece, Source, differences};
pub use shape::Shape;

/// The fewest tokens a piece needs when the reader names no number.
///
/// decision: 30, about three or four lines. Small pieces that occur many times are where the
/// most code is repeated, and the report orders groups by how much they repeat and shows the
/// first 20, so a low bar does not bury the large copies.
const DEFAULT_MIN_TOKENS: usize = 30;
/// The fewest copies a group needs when the reader names no number.
const DEFAULT_MIN_COPIES: usize = 3;

/// What counts as a duplicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The fewest tokens a piece of code needs to be compared at all.
    pub min_tokens: usize,
    /// The fewest places a piece must occur in to be reported.
    pub min_copies: usize,
    /// Whether test files are compared too.
    pub include_test_files: bool,
}

impl Default for Settings {
    /// decision: three copies, not two. Two pieces that look alike may do so by coincidence, and
    /// merging them early is the wrong abstraction; a third copy is the evidence that one
    /// decision was written several times.
    fn default() -> Self {
        Self {
            min_tokens: DEFAULT_MIN_TOKENS,
            min_copies: DEFAULT_MIN_COPIES,
            include_test_files: false,
        }
    }
}
