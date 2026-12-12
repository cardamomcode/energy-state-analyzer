//! # Codebase entropy
//!
//! The total score of a whole codebase, shown beside a diff.

/// The additive score of every analyzed file of a codebase, at the base and at the head.
///
/// decision: unlike the verdict, the total does net rises against falls (and counts new files):
/// it is the level the codebase stands at, shown beside the verdict and never as an answer to
/// it. A team that only keeps each pull request from rising can sit at a high level for good,
/// because every comparison reads zero; the total is where that stays visible. The verdict
/// refuses to net them because it judges one change, and a rise hidden by a fall elsewhere is
/// still a worse file.
/// invariant: it is the sum of the same additive file scores the table shows, so a file that
/// rises in the table rises in the total by as much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodebaseEntropy {
    pub base: usize,
    pub head: usize,
    /// How many files the head total covers.
    pub files: usize,
}

impl CodebaseEntropy {
    /// The sentence that reports the total and what the pull request did to it.
    pub(super) fn sentence(self) -> String {
        let files = format!(
            "{} file{}",
            self.files,
            if self.files == 1 { "" } else { "s" }
        );
        let change = match self.head as i64 - self.base as i64 {
            0 => "unchanged by this PR".to_owned(),
            delta if delta > 0 => format!("+{delta} with this PR"),
            delta => format!("{} fewer with this PR", -delta),
        };
        format!(
            "**Codebase entropy: {}** across {files}, {change}.",
            self.head
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: CodebaseEntropy = CodebaseEntropy {
        base: 1240,
        head: 1247,
        files: 312,
    };

    #[test]
    fn the_total_says_what_the_pull_request_did_to_it() {
        assert_eq!(
            SAMPLE.sentence(),
            "**Codebase entropy: 1247** across 312 files, +7 with this PR."
        );
        let lower = CodebaseEntropy {
            base: 1250,
            ..SAMPLE
        };
        assert_eq!(
            lower.sentence(),
            "**Codebase entropy: 1247** across 312 files, 3 fewer with this PR."
        );
        let same = CodebaseEntropy {
            base: 1247,
            ..SAMPLE
        };
        assert_eq!(
            same.sentence(),
            "**Codebase entropy: 1247** across 312 files, unchanged by this PR."
        );
    }
}
