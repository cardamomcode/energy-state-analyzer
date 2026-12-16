//! # Hotspots report
//!
//! Files that change often and score badly: the additive score of a file times the number of
//! commits that changed it in a window of history. Pure: the history is read by the caller.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::file_limit::FileLimit;
use super::history::FileChurn;
use super::{FileResult, SeverityCounts};
use crate::violation::Severity;

/// The window of history a report covers, and what was read from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// How far back the window reaches, as the reader wrote it (`6.months`).
    pub since: String,
    /// The fewest commits a file needs to be a hotspot.
    pub min_commits: usize,
    /// The commits that were counted.
    pub commits: usize,
    /// The commits left out as bulk changes or as ignored revisions.
    pub commits_skipped: usize,
}

/// A file's most serious finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopFinding {
    pub rule: &'static str,
    pub severity: Severity,
}

/// One file that is a hotspot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotspot {
    pub file_path: String,
    pub commits: usize,
    pub lines_changed: usize,
    pub score: usize,
    pub top_finding: TopFinding,
}

impl Hotspot {
    /// What files are ranked by: commits times score.
    ///
    /// decision: commits, not lines changed. A generated diff of 2000 lines would otherwise
    /// outrank a file that is edited every week. Lines changed is shown and does not rank.
    pub fn weight(&self) -> usize {
        self.commits.saturating_mul(self.score)
    }
}

/// A file with the score and the most serious finding that a ranking needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoredFile {
    pub file_path: String,
    pub score: usize,
    /// `None` for a file without findings, which scores 0.
    pub top_finding: Option<TopFinding>,
}

/// The most serious finding of a file; the first of the most serious severity.
fn top_finding(result: &FileResult) -> Option<TopFinding> {
    let mut top: Option<TopFinding> = None;
    for violation in &result.violations {
        if top
            .as_ref()
            .is_none_or(|found| violation.severity > found.severity)
        {
            top = Some(TopFinding {
                rule: violation.rule.name(),
                severity: violation.severity,
            });
        }
    }
    top
}

/// The score and top finding of an analyzed file.
pub fn scored(result: &FileResult) -> ScoredFile {
    ScoredFile {
        file_path: result.file_path.clone(),
        score: SeverityCounts::of(&result.violations).score(),
        top_finding: top_finding(result),
    }
}

/// The hotspots among `results`, heaviest first.
pub fn hotspots(
    results: &[FileResult],
    churn: &BTreeMap<String, FileChurn>,
    min_commits: usize,
) -> Vec<Hotspot> {
    let files: Vec<ScoredFile> = results.iter().map(scored).collect();
    hotspots_of(&files, churn, min_commits)
}

/// Whether a file changed in enough commits to be a hotspot. A host need not analyze any other.
pub fn changed_enough(
    churn: &BTreeMap<String, FileChurn>,
    file_path: &str,
    min_commits: usize,
) -> bool {
    churn
        .get(file_path)
        .is_some_and(|changes| changes.commits >= min_commits)
}

/// The hotspots among scored files, heaviest first.
///
/// invariant: a file with a score of 0 is never a hotspot, and neither is a file that changed
/// in fewer than `min_commits` commits, or whose path has no churn. Files of equal weight are
/// in path order.
pub fn hotspots_of(
    files: &[ScoredFile],
    churn: &BTreeMap<String, FileChurn>,
    min_commits: usize,
) -> Vec<Hotspot> {
    let mut found: Vec<Hotspot> = files
        .iter()
        .filter_map(|file| {
            let changes = churn.get(&file.file_path)?;
            let top_finding = file.top_finding.clone()?;
            (file.score > 0 && changed_enough(churn, &file.file_path, min_commits)).then(|| {
                Hotspot {
                    file_path: file.file_path.clone(),
                    commits: changes.commits,
                    lines_changed: changes.lines_changed,
                    score: file.score,
                    top_finding,
                }
            })
        })
        .collect();
    found.sort_by(|left, right| {
        right
            .weight()
            .cmp(&left.weight())
            .then_with(|| left.file_path.cmp(&right.file_path))
    });
    found
}

/// How many hotspots a limit shows.
fn shown(found: &[Hotspot], limit: FileLimit) -> &[Hotspot] {
    match limit {
        FileLimit::Worst(count) => &found[..found.len().min(count.get())],
        FileLimit::Every => found,
    }
}

/// The hotspots as a Markdown table, without a trailing newline.
///
/// invariant: with no hotspots the report is the title and one sentence that says what was
/// looked for, so an empty answer is not read as a failure to look.
pub fn render_hotspots_markdown(found: &[Hotspot], window: &Window, limit: FileLimit) -> String {
    let title = format!(
        "# Hotspots: Files That Change Often and Score Badly (since `{}`)",
        window.since
    );
    let commits = format!(
        "{} commit{} read",
        window.commits,
        if window.commits == 1 { "" } else { "s" }
    );
    let skipped = match window.commits_skipped {
        0 => String::new(),
        count => format!(", {count} skipped as bulk or ignored changes"),
    };
    if found.is_empty() {
        return format!(
            "{title}\n\nNo hotspots: no file with a score above 0 changed in at least {} commits \
             ({commits}{skipped}).",
            window.min_commits
        );
    }
    let rows = shown(found, limit).iter().map(|hotspot| {
        format!(
            "| {} | {} | {} | {} | {} ({}) |",
            hotspot.file_path,
            hotspot.commits,
            hotspot.score,
            hotspot.weight(),
            hotspot.top_finding.rule,
            hotspot.top_finding.severity.name()
        )
    });
    let shown_count = shown(found, limit).len();
    let showing = if shown_count < found.len() {
        format!(
            "Showing the {shown_count} heaviest of {} hotspots. ",
            found.len()
        )
    } else {
        String::new()
    };
    let footer = format!(
        "_{showing}Hotspot = commits × score; {commits}{skipped}; a hotspot changed in at least {} commits._",
        window.min_commits
    );
    [
        title,
        String::new(),
        "| File | Commits | Score | Hotspot | Top finding |".to_owned(),
        "| --- | ---: | ---: | ---: | --- |".to_owned(),
    ]
    .into_iter()
    .chain(rows)
    .chain([String::new(), footer])
    .collect::<Vec<_>>()
    .join("\n")
}

/// The hotspots as the JSON report.
///
/// invariant: `hotspotsFound` counts every hotspot and `hotspots` lists those the limit shows,
/// so a reader can tell a short list from a truncated one.
pub fn hotspots_report(found: &[Hotspot], window: &Window, limit: FileLimit) -> Value {
    let rows: Vec<Value> = shown(found, limit)
        .iter()
        .map(|hotspot| {
            let mut row = Map::new();
            row.insert("filePath".to_owned(), json!(hotspot.file_path));
            row.insert("commits".to_owned(), json!(hotspot.commits));
            row.insert("linesChanged".to_owned(), json!(hotspot.lines_changed));
            row.insert("score".to_owned(), json!(hotspot.score));
            row.insert("hotspot".to_owned(), json!(hotspot.weight()));
            row.insert(
                "topFinding".to_owned(),
                json!({
                    "type": hotspot.top_finding.rule,
                    "severity": hotspot.top_finding.severity.name(),
                }),
            );
            Value::Object(row)
        })
        .collect();
    json!({
        "since": window.since,
        "minCommits": window.min_commits,
        "commitsScanned": window.commits,
        "commitsSkipped": window.commits_skipped,
        "hotspotsFound": found.len(),
        "hotspots": rows,
    })
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;
    use esa_grammars::Position;

    use crate::violation::{Rule, Violation};

    fn result(file_path: &str, severities: &[Severity]) -> FileResult {
        FileResult {
            file_path: file_path.to_owned(),
            violations: severities
                .iter()
                .map(|severity| {
                    Violation::new(
                        Rule::Nesting,
                        *severity,
                        Position { line: 0, column: 0 },
                        String::new(),
                    )
                })
                .collect(),
        }
    }

    fn churn(pairs: &[(&str, usize)]) -> BTreeMap<String, FileChurn> {
        pairs
            .iter()
            .map(|(file, commits)| {
                (
                    (*file).to_owned(),
                    FileChurn {
                        commits: *commits,
                        lines_changed: commits * 10,
                    },
                )
            })
            .collect()
    }

    fn window() -> Window {
        Window {
            since: "6.months".to_owned(),
            min_commits: 2,
            commits: 40,
            commits_skipped: 0,
        }
    }

    fn sample() -> Vec<Hotspot> {
        hotspots(
            &[
                result("busy.py", &[Severity::Medium]),
                result("calm.py", &[Severity::High, Severity::Low]),
                result("clean.py", &[]),
                result("once.py", &[Severity::High]),
                result("unseen.py", &[Severity::High]),
            ],
            &churn(&[
                ("busy.py", 9),
                ("calm.py", 2),
                ("clean.py", 30),
                ("once.py", 1),
            ]),
            2,
        )
    }

    #[test]
    fn files_are_ranked_by_commits_times_score() {
        let found = sample();
        let ranked: Vec<(&str, usize)> = found
            .iter()
            .map(|hotspot| (hotspot.file_path.as_str(), hotspot.weight()))
            .collect();
        assert_eq!(ranked, [("busy.py", 36), ("calm.py", 20)]);
    }

    #[test]
    fn a_clean_file_a_single_commit_and_a_file_without_history_are_not_hotspots() {
        let names: Vec<String> = sample()
            .into_iter()
            .map(|hotspot| hotspot.file_path)
            .collect();
        assert!(
            ["clean.py", "once.py", "unseen.py"]
                .iter()
                .all(|name| !names.iter().any(|found| found == name))
        );
    }

    #[test]
    fn equal_weights_are_in_path_order() {
        let found = hotspots(
            &[
                result("b.py", &[Severity::Low]),
                result("a.py", &[Severity::Low]),
            ],
            &churn(&[("a.py", 3), ("b.py", 3)]),
            2,
        );
        let names: Vec<&str> = found
            .iter()
            .map(|hotspot| hotspot.file_path.as_str())
            .collect();
        assert_eq!(names, ["a.py", "b.py"]);
    }

    #[test]
    fn the_top_finding_is_the_first_of_the_highest_severity() {
        let found = hotspots(
            &[result(
                "a.py",
                &[Severity::Low, Severity::High, Severity::High],
            )],
            &churn(&[("a.py", 2)]),
            2,
        );
        assert_eq!(found[0].top_finding.severity, Severity::High);
    }

    #[test]
    fn markdown_lists_the_heaviest_and_says_what_a_limit_left_out() {
        let limit = FileLimit::Worst(NonZeroUsize::new(1).unwrap());
        let text = render_hotspots_markdown(&sample(), &window(), limit);
        assert!(text.contains("| busy.py | 9 | 4 | 36 | nesting (medium) |"));
        assert!(!text.contains("calm.py"));
        assert!(text.contains("Showing the 1 heaviest of 2 hotspots."));
        let every = render_hotspots_markdown(&sample(), &window(), FileLimit::Every);
        assert!(every.contains("calm.py") && !every.contains("Showing the"));
    }

    #[test]
    fn markdown_with_no_hotspots_says_what_was_looked_for() {
        assert_eq!(
            render_hotspots_markdown(&[], &window(), FileLimit::DEFAULT),
            "# Hotspots: Files That Change Often and Score Badly (since `6.months`)\n\n\
             No hotspots: no file with a score above 0 changed in at least 2 commits (40 commits read)."
        );
    }

    #[test]
    fn json_counts_every_hotspot_and_lists_the_limited_ones() {
        let limit = FileLimit::Worst(NonZeroUsize::new(1).unwrap());
        let report = hotspots_report(&sample(), &window(), limit);
        assert_eq!(report["hotspotsFound"], 2);
        assert_eq!(report["hotspots"].as_array().unwrap().len(), 1);
        assert_eq!(report["hotspots"][0]["hotspot"], 36);
        assert_eq!(report["hotspots"][0]["topFinding"]["type"], "nesting");
        assert_eq!(report["commitsScanned"], 40);
    }
}
