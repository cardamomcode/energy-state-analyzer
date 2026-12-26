//! # Human report
//!
//! The longer report for a person auditing a repository: a section per flagged file, worst
//! first, with each kind of finding explained, and a total evaluation. On a large scan only the
//! worst files get a section (see [`FileLimit`]); the evaluation always counts every file.
//!
//! It scores a file from 0.0 to 10.0. That score is separate from the additive score of the
//! JSON and compact Markdown reports: it ranks files by their worst function and proves nothing
//! about testing effort.

use super::file_limit::{FileLimit, Omission};
use super::{FileResult, SeverityCounts};
use crate::grouping::group_in_order;
use crate::rule::Rule;
use crate::violation::{Severity, Violation};

/// A complexity at or above this value has the highest score.
const HIGHEST_SCORED_COMPLEXITY: i64 = 100;
const SCORE_CEILING: f64 = 10.0;
/// Scores below this are low risk.
const LOW_BELOW: f64 = 4.0;
/// Scores below this are medium risk.
const MEDIUM_BELOW: f64 = 7.0;
/// Scores below this are high risk; the rest are critical.
const HIGH_BELOW: f64 = 9.0;
/// The score of a file without a complexity value, by its worst finding.
const HIGH_FINDING_SCORE: f64 = 7.5;
const MEDIUM_FINDING_SCORE: f64 = 5.0;
const LOW_FINDING_SCORE: f64 = 2.0;
/// The score has one decimal.
const SCORE_SCALE: f64 = 10.0;

/// The anchors of the curve from a complexity value to a score; values between two anchors are
/// interpolated on a straight line.
const COMPLEXITY_CURVE: [(i64, f64); 5] = [(0, 0.0), (10, 3.9), (20, 6.9), (50, 8.9), (100, 10.0)];

const SCORE_LEGEND: &str = "## Score legend

_Scores use the familiar [CVSS 0–10 severity bands](https://www.first.org/cvss/v3.1/specification-document#t5) to communicate the seriousness of analyzer findings. These are code complexity and maintainability scores, not security vulnerability scores._

| Score | Severity | Meaning and action | Cyclomatic/cognitive input |
| --- | --- | --- | --- |
| 0.0 | None | No violations found | — |
| 0.1–3.9 | Low | Relatively simple; keep changes small and verify behavior | 1–10 |
| 4.0–6.9 | Medium | Becoming harder to understand and test; simplify branching or nesting | 11–20 |
| 7.0–8.9 | High | Complex and difficult to verify; separate responsibilities and test decisions independently | 21–50 |
| 9.0–10.0 | Critical | Extremely complex; restructure into smaller, independently understandable and testable units | 50+ |

_Cyclomatic complexity describes independent control-flow paths; cognitive complexity estimates reading effort. The report applies the same numeric curve to both as a prioritization heuristic, not evidence that they measure equivalent effort. A file with no complexity violations instead gets a fixed score from its worst other finding (Low 2.0 / Medium 5.0 / High 7.5)._";

const MAXIMUM_NOTE: &str = "This is the _maximum_ file score, not an average across files — see the note at the top of this report for why an average would hide the file most worth fixing.";

/// The band a score falls in. These are distinct from the severities of findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Risk {
    None,
    Low,
    Medium,
    High,
    Critical,
}

impl Risk {
    const ALL: [Risk; 5] = [
        Risk::None,
        Risk::Low,
        Risk::Medium,
        Risk::High,
        Risk::Critical,
    ];

    fn of(score: f64) -> Self {
        if score <= 0.0 {
            Self::None
        } else if score < LOW_BELOW {
            Self::Low
        } else if score < MEDIUM_BELOW {
            Self::Medium
        } else if score < HIGH_BELOW {
            Self::High
        } else {
            Self::Critical
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }

    /// What the band means and what to do about it.
    fn description(self) -> &'static str {
        match self {
            Self::None => "no violations found",
            Self::Low => "relatively simple; keep changes small and verify behavior",
            Self::Medium => "becoming harder to understand and test; simplify branching or nesting",
            Self::High => {
                "complex and difficult to verify; separate responsibilities and test decisions independently"
            }
            Self::Critical => {
                "extremely complex; restructure into smaller, independently understandable and testable units"
            }
        }
    }
}

/// How the report names a rule and explains the burden behind it.
struct Category {
    rule: Rule,
    label: &'static str,
    /// Absent for the two complexity rules, which are explained by their score.
    blurb: Option<&'static str>,
}

/// invariant: every rule has exactly one row; a test checks it.
const CATEGORIES: [Category; 17] = [
    Category {
        rule: Rule::Nesting,
        label: "Nesting depth",
        blurb: Some(
            "control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once",
        ),
    },
    Category {
        rule: Rule::Complexity,
        label: "Cyclomatic complexity",
        blurb: None,
    },
    Category {
        rule: Rule::Cognitive,
        label: "Cognitive complexity",
        blurb: None,
    },
    Category {
        rule: Rule::Naming,
        label: "Naming",
        blurb: Some("naming that obscures intent"),
    },
    Category {
        rule: Rule::Coherence,
        label: "File coherence",
        blurb: Some(
            "the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit",
        ),
    },
    Category {
        rule: Rule::Magic,
        label: "Magic values",
        blurb: Some("unnamed literals standing in for a value that deserves a name"),
    },
    Category {
        rule: Rule::Parameters,
        label: "Parameter count",
        blurb: Some("a function with enough parameters that call sites are easy to get wrong"),
    },
    Category {
        rule: Rule::Inversion,
        label: "Inversion opportunities",
        blurb: Some(
            "terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation",
        ),
    },
    Category {
        rule: Rule::PrimitiveObsession,
        label: "Primitive obsession",
        blurb: Some(
            "adjacent same-typed values a caller could silently swap without the compiler noticing",
        ),
    },
    Category {
        rule: Rule::MatchOpportunity,
        label: "Match opportunities",
        blurb: Some(
            "an if/elif chain on one variable that would read more clearly as a match/switch",
        ),
    },
    Category {
        rule: Rule::LogicalControlFlow,
        label: "Logical operator as control flow",
        blurb: Some("&&/|| used to hide an if statement"),
    },
    Category {
        rule: Rule::OpaqueBoolean,
        label: "Opaque boolean literals",
        blurb: Some("a bare true/false at a call site that only makes sense by reading the callee"),
    },
    Category {
        rule: Rule::OversizedBlock,
        label: "Oversized blocks",
        blurb: Some("a nested block that holds too many steps of its own"),
    },
    Category {
        rule: Rule::ParseDontValidate,
        label: "Parse, don't validate",
        blurb: Some("a checked property that is not preserved in the returned type"),
    },
    Category {
        rule: Rule::ImpedanceMismatch,
        label: "Impedance mismatches",
        blurb: Some("a function whose callers in one file all adapt to it in the same way"),
    },
    Category {
        rule: Rule::Suppression,
        label: "Suppression directives",
        blurb: Some(
            "an esa-ignore comment that names an unknown violation type, or no longer matches any violation",
        ),
    },
    Category {
        rule: Rule::SyntaxError,
        label: "Syntax errors",
        blurb: Some(
            "a file the parser could not read completely, so its other findings may be incomplete",
        ),
    },
];

fn category(rule: Rule) -> &'static Category {
    CATEGORIES
        .iter()
        .find(|entry| entry.rule == rule)
        .expect("every rule has a row in the table")
}

/// A value rounded to one decimal, with a value exactly halfway between two going to the even
/// one.
///
/// invariant: this is the reference runtime's `Math.Round(value, 1)` step for step: scale by
/// ten in floating point, round half up, and step back from an odd result when the scaled value
/// was exactly a half. Both implementations then print the same score for every complexity.
fn round_to_one_decimal(value: f64) -> f64 {
    const HALF: f64 = 0.5;
    let scaled = value * SCORE_SCALE;
    let nearest = (scaled + HALF).floor();
    let is_odd = nearest % 2.0 != 0.0;
    let rounded = if nearest - scaled == HALF && is_odd {
        nearest - 1.0
    } else {
        nearest
    };
    rounded / SCORE_SCALE
}

/// The score of a complexity value: zero or less scores 0.0, a hundred or more scores 10.0, and
/// a value between is interpolated on the curve and rounded to one decimal.
fn complexity_score(value: i64) -> f64 {
    if value <= 0 {
        return 0.0;
    }
    if value >= HIGHEST_SCORED_COMPLEXITY {
        return SCORE_CEILING;
    }
    COMPLEXITY_CURVE
        .windows(2)
        .find(|segment| value <= segment[1].0)
        .map_or(SCORE_CEILING, |segment| {
            let ((from_value, from_score), (to_value, to_score)) = (segment[0], segment[1]);
            let ratio = (value - from_value) as f64 / (to_value - from_value) as f64;
            round_to_one_decimal(from_score + ratio * (to_score - from_score))
        })
}

/// The complexity a cyclomatic or cognitive finding measured.
///
/// invariant: read from the finding's `measure`, never from its message.
fn stated_complexity(violation: &Violation) -> Option<i64> {
    matches!(violation.rule, Rule::Complexity | Rule::Cognitive)
        .then_some(violation.measure)
        .flatten()
}

/// The complexities the findings state, highest first.
fn complexities<'a>(violations: impl IntoIterator<Item = &'a Violation>) -> Vec<i64> {
    let mut values: Vec<i64> = violations
        .into_iter()
        .filter_map(stated_complexity)
        .collect();
    values.sort_unstable_by(|first, second| second.cmp(first));
    values
}

/// The score of one file: that of its highest stated complexity, or else a fixed score for its
/// worst finding.
///
/// invariant: findings without a complexity value never make a file critical.
fn file_score(violations: &[Violation]) -> f64 {
    let has = |severity| violations.iter().any(|found| found.severity == severity);
    match complexities(violations).first() {
        Some(worst) => complexity_score(*worst),
        None if has(Severity::High) => HIGH_FINDING_SCORE,
        None if has(Severity::Medium) => MEDIUM_FINDING_SCORE,
        None if !violations.is_empty() => LOW_FINDING_SCORE,
        None => 0.0,
    }
}

/// The line for complexity findings: their values, and the band of the worst. `None` when no
/// finding measured one.
fn complexity_line(label: &str, violations: &[&Violation]) -> Option<String> {
    let values = complexities(violations.iter().copied());
    let worst = *values.first()?;
    let score = complexity_score(worst);
    let risk = Risk::of(score);
    let count = if values.len() == 1 {
        format!("1 function scores {worst}")
    } else {
        let listed: Vec<String> = values.iter().map(i64::to_string).collect();
        format!(
            "{} functions score {} (worst: {worst})",
            values.len(),
            listed.join(", ")
        )
    };
    Some(format!(
        "- **{label}**: {count} — score {score:.1} ({}): {}.",
        risk.label(),
        risk.description()
    ))
}

/// The line for findings of any other rule: how many, of which severities, and what they mean.
fn count_line(entry: &Category, violations: &[&Violation]) -> String {
    let severities: Vec<String> = [Severity::High, Severity::Medium, Severity::Low]
        .into_iter()
        .filter_map(|severity| {
            let count = violations
                .iter()
                .filter(|found| found.severity == severity)
                .count();
            (count > 0).then(|| format!("{count} {}", severity.name()))
        })
        .collect();
    let plural = if violations.len() == 1 { "" } else { "s" };
    let meaning = entry
        .blurb
        .map(|blurb| format!(" — {blurb}"))
        .unwrap_or_default();
    format!(
        "- **{}**: {} finding{plural} ({}){meaning}.",
        entry.label,
        violations.len(),
        severities.join(", ")
    )
}

/// A file's heading with its band and score, then one line per rule in the order the rules
/// first occur.
fn file_section(result: &FileResult) -> String {
    let groups = group_in_order(&result.violations, |violation| violation.rule);
    let score = file_score(&result.violations);
    let heading = format!(
        "## {} — {} (score {score:.1})",
        result.file_path,
        Risk::of(score).label()
    );
    let lines = groups.iter().filter_map(|(rule, members)| {
        let entry = category(*rule);
        match entry.blurb {
            None => complexity_line(entry.label, members),
            Some(_) => Some(count_line(entry, members)),
        }
    });
    [heading, String::new()]
        .into_iter()
        .chain(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The sentence that names the repository's score and the file that sets it.
///
/// decision: the repository's score is its worst file's score, not an average, which would hide
/// the file most worth fixing. Of several files with the highest score the first scanned is
/// named.
fn repository_line(scores: &[(&str, f64)]) -> String {
    let worst = scores.iter().fold(("", 0.0), |winner, candidate| {
        if candidate.1 > winner.1 {
            *candidate
        } else {
            winner
        }
    });
    if worst.1 <= 0.0 {
        return "**Repo score: 0.0 (None)** — no violations were found anywhere in the scan."
            .to_owned();
    }
    let risk = Risk::of(worst.1);
    format!(
        "**Repo score: {:.1} ({})** — driven by the worst file in the scan, `{}` ({}).",
        worst.1,
        risk.label(),
        worst.0,
        risk.description()
    )
}

/// The human report for the given files, without a trailing newline.
///
/// invariant: flagged files are listed by falling score, and files with the same score keep
/// their scan order. A limit keeps the first files of that order, so of several files with the
/// score at the limit the first scanned are kept.
/// invariant: a note after the sections says how many were left out. It is present exactly when
/// the limit left some out.
pub fn render_human(results: &[FileResult], limit: FileLimit) -> String {
    let scores: Vec<(&str, f64)> = results
        .iter()
        .map(|result| (result.file_path.as_str(), file_score(&result.violations)))
        .collect();
    let mut flagged: Vec<(&FileResult, f64)> = results
        .iter()
        .zip(&scores)
        .filter(|(result, _)| !result.violations.is_empty())
        .map(|(result, (_, score))| (result, *score))
        .collect();
    flagged.sort_by(|first, second| second.1.total_cmp(&first.1));

    let total = SeverityCounts::total(results);
    let findings = total.low + total.medium + total.high;
    let plural = |count: usize| if count == 1 { "" } else { "s" };

    let opening = [
        "# Energy State Report".to_owned(),
        String::new(),
        SCORE_LEGEND.to_owned(),
        String::new(),
        format!(
            "**{} file{} scanned** — {} with no findings, {} flagged",
            results.len(),
            plural(results.len()),
            results.len() - flagged.len(),
            flagged.len()
        ),
        String::new(),
    ];
    let omission = Omission::of(limit, flagged.len());
    let shown = omission
        .as_ref()
        .map_or(flagged.len(), |omission| omission.shown);
    let sections = flagged
        .iter()
        .take(shown)
        .flat_map(|(result, _)| [file_section(result), String::new()]);
    let omission = omission
        .map(|omission| [omission.note(), String::new()])
        .into_iter()
        .flatten();
    let evaluation = [
        "## Total evaluation".to_owned(),
        String::new(),
        repository_line(&scores),
        String::new(),
        MAXIMUM_NOTE.to_owned(),
        String::new(),
        "| Risk | Files |".to_owned(),
        "| --- | --- |".to_owned(),
    ];
    let bands = Risk::ALL.into_iter().map(|risk| {
        let files = scores
            .iter()
            .filter(|(_, score)| Risk::of(*score) == risk)
            .count();
        format!("| {} | {files} |", risk.label())
    });
    let closing = [
        String::new(),
        format!(
            "**{findings} total finding{}** ({} high, {} medium, {} low) — breadth of issues across the scan, independent of peak severity.",
            plural(findings),
            total.high,
            total.medium,
            total.low
        ),
    ];
    opening
        .into_iter()
        .chain(sections)
        .chain(omission)
        .chain(evaluation)
        .chain(bands)
        .chain(closing)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::test_support::{file, finding};

    /// A cyclomatic finding that measured `value`. Its message states another number, so a
    /// test that passes shows the report does not read the message.
    fn complexity(value: i64) -> Violation {
        Violation {
            measure: Some(value),
            ..finding(
                Rule::Complexity,
                Severity::High,
                "High cyclomatic complexity: 99. Consider breaking down this function.",
            )
        }
    }

    #[test]
    fn a_complexity_is_the_measure_of_a_complexity_finding_and_never_its_message() {
        let unmeasured = finding(Rule::Cognitive, Severity::High, "complexity: 40");
        let nesting = Violation {
            measure: Some(40),
            ..finding(
                Rule::Nesting,
                Severity::High,
                "Excessive nesting depth: 40.",
            )
        };
        assert_eq!(stated_complexity(&complexity(12)), Some(12));
        assert_eq!(stated_complexity(&unmeasured), None);
        assert_eq!(stated_complexity(&nesting), None);
    }

    #[test]
    fn every_rule_has_a_category() {
        for rule in Rule::ALL {
            assert_eq!(category(rule).rule, rule);
        }
    }

    #[test]
    fn the_curve_is_interpolated_between_its_anchors_and_clamped_outside() {
        let scores: Vec<f64> = [-3, 0, 1, 5, 10, 11, 15, 20, 35, 50, 75, 99, 100, 400]
            .into_iter()
            .map(complexity_score)
            .collect();
        assert_eq!(
            scores,
            [
                0.0, 0.0, 0.4, 2.0, 3.9, 4.2, 5.4, 6.9, 7.9, 8.9, 9.4, 10.0, 10.0, 10.0
            ]
        );
    }

    #[test]
    fn a_score_falls_in_the_band_its_bounds_name() {
        let bands: Vec<&str> = [0.0, 0.1, 3.9, 4.0, 6.9, 7.0, 8.9, 9.0, 10.0]
            .into_iter()
            .map(|score| Risk::of(score).label())
            .collect();
        assert_eq!(
            bands,
            [
                "None", "Low", "Low", "Medium", "Medium", "High", "High", "Critical", "Critical"
            ]
        );
    }

    #[test]
    fn a_file_scores_by_its_worst_complexity_or_else_by_its_worst_finding() {
        let magic = |severity| finding(Rule::Magic, severity, "Magic number: 7.");
        assert_eq!(
            file_score(&[complexity(12), complexity(30), magic(Severity::High)]),
            7.6
        );
        assert_eq!(
            file_score(&[magic(Severity::Low), magic(Severity::High)]),
            7.5
        );
        assert_eq!(file_score(&[magic(Severity::Medium)]), 5.0);
        assert_eq!(file_score(&[magic(Severity::Low)]), 2.0);
        assert_eq!(file_score(&[]), 0.0);
    }

    #[test]
    fn a_section_explains_each_rule_in_the_order_it_first_occurs() {
        let result = file(
            "src/a.py",
            vec![
                finding(Rule::Magic, Severity::Low, "Magic number: 7."),
                complexity(12),
                finding(Rule::Magic, Severity::Medium, "Magic number: 9."),
                complexity(30),
            ],
        );
        assert_eq!(
            file_section(&result),
            "## src/a.py — High (score 7.6)\n\n- **Magic values**: 2 findings (1 medium, 1 low) — unnamed literals standing in for a value that deserves a name.\n- **Cyclomatic complexity**: 2 functions score 30, 12 (worst: 30) — score 7.6 (High): complex and difficult to verify; separate responsibilities and test decisions independently."
        );
    }

    #[test]
    fn flagged_files_are_listed_worst_first_and_the_first_worst_file_sets_the_repo_score() {
        let results = [
            file("clean.py", vec![]),
            file("low.py", vec![finding(Rule::Magic, Severity::Low, "m")]),
            file("first.py", vec![complexity(60)]),
            file("second.py", vec![complexity(60)]),
        ];
        let report = render_human(&results, FileLimit::Every);

        let headings: Vec<&str> = report
            .lines()
            .filter(|line| line.starts_with("## ") && line.contains(".py"))
            .collect();
        assert_eq!(
            headings,
            [
                "## first.py — Critical (score 9.1)",
                "## second.py — Critical (score 9.1)",
                "## low.py — Low (score 2.0)"
            ]
        );
        assert!(report.contains("**4 files scanned** — 1 with no findings, 3 flagged"));
        assert!(report.contains(
            "**Repo score: 9.1 (Critical)** — driven by the worst file in the scan, `first.py`"
        ));
        assert!(
            report.contains(
                "| None | 1 |\n| Low | 1 |\n| Medium | 0 |\n| High | 0 |\n| Critical | 2 |"
            )
        );
        assert!(report.ends_with("**3 total findings** (2 high, 0 medium, 1 low) — breadth of issues across the scan, independent of peak severity."));
    }

    #[test]
    fn a_scan_without_findings_has_no_sections_and_a_zero_score() {
        let report = render_human(&[file("clean.py", vec![])], FileLimit::DEFAULT);
        assert!(
            report.contains(
                "**1 file scanned** — 1 with no findings, 0 flagged\n\n## Total evaluation"
            )
        );
        assert!(report.contains(
            "**Repo score: 0.0 (None)** — no violations were found anywhere in the scan."
        ));
        assert!(report.contains("**0 total findings**"));
    }

    fn flagged_files(count: usize) -> Vec<FileResult> {
        (0..count)
            .map(|index| file(&format!("f{index}.py"), vec![complexity(index as i64 + 1)]))
            .collect()
    }

    fn headings(report: &str) -> Vec<&str> {
        report
            .lines()
            .filter(|line| line.starts_with("## ") && line.contains(".py"))
            .collect()
    }

    fn limit(files: usize) -> FileLimit {
        FileLimit::Worst(std::num::NonZeroUsize::new(files).unwrap())
    }

    #[test]
    fn a_limit_keeps_the_highest_scoring_files_and_counts_every_file_in_the_evaluation() {
        let results = flagged_files(5);
        let report = render_human(&results, limit(2));

        assert_eq!(
            headings(&report),
            ["## f4.py — Low (score 2.0)", "## f3.py — Low (score 1.6)"]
        );
        assert!(report.contains("**5 files scanned** — 0 with no findings, 5 flagged"));
        assert!(report.contains("| Low | 5 |"));
        assert!(report.contains("**5 total findings**"));
        assert!(report.contains("driven by the worst file in the scan, `f4.py`"));
    }

    #[test]
    fn a_report_that_leaves_files_out_says_how_many_and_before_the_evaluation() {
        let report = render_human(&flagged_files(5), limit(2));
        let note = "_Showing the 2 highest-scoring of 5 flagged files; the evaluation below counts all of them. Use `--top N` for another number of files or `--full` for every file._";

        assert!(report.contains(&format!("{note}\n\n## Total evaluation")));
    }

    #[test]
    fn a_scan_within_the_limit_prints_what_every_file_would() {
        let results = flagged_files(3);
        let within = render_human(&results, limit(3));

        assert_eq!(within, render_human(&results, FileLimit::Every));
        assert!(!within.contains("Showing the"));
        assert_eq!(render_human(&results, limit(9)), within);
    }

    #[test]
    fn of_files_with_the_score_at_the_limit_the_first_scanned_is_kept() {
        let results = [
            file("first.py", vec![complexity(60)]),
            file("second.py", vec![complexity(60)]),
        ];
        assert_eq!(
            headings(&render_human(&results, limit(1))),
            ["## first.py — Critical (score 9.1)"]
        );
    }

    #[test]
    fn the_default_limit_is_the_worst_fifty() {
        let report = render_human(&flagged_files(51), FileLimit::DEFAULT);

        assert_eq!(headings(&report).len(), 50);
        assert!(report.contains("Showing the 50 highest-scoring of 51 flagged files"));
        assert_eq!(
            headings(&render_human(&flagged_files(50), FileLimit::DEFAULT)).len(),
            50
        );
    }
}
