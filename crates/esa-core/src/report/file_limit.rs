//! # File limit
//!
//! How many of a scan's flagged files the human report describes in a section of their own, and
//! the note that says how many it left out.

use std::num::NonZeroUsize;

/// How many flagged files get a section when the reader names no limit.
const DEFAULT_FILE_LIMIT: NonZeroUsize = NonZeroUsize::new(50).unwrap();

/// How many of the flagged files the report describes in a section of their own.
///
/// decision: a scan of thousands of flagged files would print thousands of sections and bury the
/// evaluation under them, so the report shows the worst files only, unless the reader asks for
/// every file. A scan with no more flagged files than the limit prints exactly what it printed
/// before the limit existed.
/// invariant: the limit decides which sections are printed and nothing else. The file counts,
/// the repo score, the risk table, and the finding totals always cover every scanned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileLimit {
    /// A section for each of this many files at most: those with the highest scores.
    Worst(NonZeroUsize),
    /// A section for every flagged file.
    Every,
}

impl FileLimit {
    /// What a report shows when the reader asks for neither a limit nor every file: the worst 50.
    pub const DEFAULT: Self = Self::Worst(DEFAULT_FILE_LIMIT);
}

/// What a limit left out of a report: it has sections for `shown` of the `flagged` files.
///
/// invariant: `shown` is less than `flagged`. A limit that leaves nothing out has no omission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Omission {
    pub shown: usize,
    pub flagged: usize,
}

impl Omission {
    /// What `limit` leaves out of `flagged` files, or `None` when it leaves none out.
    pub fn of(limit: FileLimit, flagged: usize) -> Option<Self> {
        match limit {
            FileLimit::Worst(files) if files.get() < flagged => Some(Self {
                shown: files.get(),
                flagged,
            }),
            FileLimit::Worst(_) | FileLimit::Every => None,
        }
    }

    /// The line that tells the reader some flagged files have no section, and how to get them.
    ///
    /// It is the only place the report names the command-line flags that change the limit,
    /// because a reader who sees fewer files than were flagged needs to know what to do about it.
    pub fn note(&self) -> String {
        format!(
            "_Showing the {} highest-scoring of {} flagged files; the evaluation below counts all of them. Use `--top N` for another number of files or `--full` for every file._",
            self.shown, self.flagged
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worst(files: usize) -> FileLimit {
        FileLimit::Worst(NonZeroUsize::new(files).unwrap())
    }

    #[test]
    fn a_limit_below_the_flagged_files_leaves_the_rest_out() {
        assert_eq!(
            Omission::of(worst(2), 5),
            Some(Omission {
                shown: 2,
                flagged: 5
            })
        );
    }

    #[test]
    fn a_limit_at_or_above_the_flagged_files_or_none_leaves_nothing_out() {
        assert_eq!(Omission::of(worst(5), 5), None);
        assert_eq!(Omission::of(worst(9), 5), None);
        assert_eq!(Omission::of(worst(1), 0), None);
        assert_eq!(Omission::of(FileLimit::Every, 5000), None);
    }

    #[test]
    fn the_default_is_the_worst_fifty() {
        assert_eq!(FileLimit::DEFAULT, worst(50));
    }
}
