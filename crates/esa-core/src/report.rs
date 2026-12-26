//! # Report
//!
//! Per-file findings as the published scan reports. This file holds the additive score, the
//! severity counts, and the JSON report; `markdown` is the compact table, `human` the longer
//! prioritized report and `file_limit` how many files it describes, `sarif` the code-scanning format, and `diff` the comparison with a base
//! revision.

pub mod diff;
pub mod duplicates;
pub mod file_limit;
pub mod history;
pub mod hotspots;
pub mod human;
pub mod markdown;
pub mod sarif;
#[cfg(test)]
mod test_support;
pub mod total;

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::violation::{Severity, Violation};

/// Weight of a medium finding in the additive score; a low finding weighs 1.
const MEDIUM_WEIGHT: usize = 4;
/// Weight of a high finding in the additive score.
const HIGH_WEIGHT: usize = 9;

/// One analyzed file: its path as reported and its findings. No findings records a clean file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    pub file_path: String,
    pub violations: Vec<Violation>,
}

/// How many findings fall in each severity band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeverityCounts {
    pub low: usize,
    pub medium: usize,
    pub high: usize,
}

impl SeverityCounts {
    /// The counts of a list of findings.
    pub fn of(violations: &[Violation]) -> Self {
        let count = |severity| {
            violations
                .iter()
                .filter(|violation| violation.severity == severity)
                .count()
        };
        Self {
            low: count(Severity::Low),
            medium: count(Severity::Medium),
            high: count(Severity::High),
        }
    }

    /// The additive score of a list of findings; see `score`.
    pub fn score_of(violations: &[Violation]) -> usize {
        Self::of(violations).score()
    }

    /// The counts of several files together.
    pub fn total(results: &[FileResult]) -> Self {
        results
            .iter()
            .map(|result| Self::of(&result.violations))
            .fold(Self::default(), |sum, counts| Self {
                low: sum.low + counts.low,
                medium: sum.medium + counts.medium,
                high: sum.high + counts.high,
            })
    }

    /// The additive score: low + 4 × medium + 9 × high.
    ///
    /// invariant: the weights 1/4/9 are the published metric that reports and diffs are compared
    /// by across releases.
    pub fn score(self) -> usize {
        self.low + MEDIUM_WEIGHT * self.medium + HIGH_WEIGHT * self.high
    }

    /// Whether any finding is at or above `level`, the rule a scan's exit code follows.
    pub fn has_at_or_above(self, level: Severity) -> bool {
        match level {
            Severity::Low => self.low + self.medium + self.high > 0,
            Severity::Medium => self.medium + self.high > 0,
            Severity::High => self.high > 0,
        }
    }

    fn json(self) -> Value {
        json!({ "low": self.low, "medium": self.medium, "high": self.high })
    }
}

fn violation_json(violation: &Violation) -> Value {
    let hotspots: Vec<Value> = violation
        .hotspots
        .iter()
        .map(|hotspot| json!({ "line": hotspot.line, "weight": hotspot.weight }))
        .collect();
    json!({
        "line": violation.line,
        "column": violation.column,
        "type": violation.rule.name(),
        "severity": violation.severity.name(),
        "message": violation.message,
        "hotspots": hotspots,
    })
}

fn file_json(result: &FileResult) -> Value {
    let counts = SeverityCounts::of(&result.violations);
    let mut by_type: BTreeMap<&str, usize> = BTreeMap::new();
    for violation in &result.violations {
        *by_type.entry(violation.rule.name()).or_default() += 1;
    }
    let by_type: Map<String, Value> = by_type
        .into_iter()
        .map(|(name, count)| (name.to_owned(), json!(count)))
        .collect();
    json!({
        "filePath": result.file_path,
        "score": counts.score(),
        "counts": counts.json(),
        "byType": by_type,
        "violations": result.violations.iter().map(violation_json).collect::<Vec<_>>(),
    })
}

/// The JSON scan report for the given files, in the order given.
///
/// invariant: key order, key names, and the two-space layout of `render_json` are the published
/// contract that scripts and agents parse.
/// decision: files without findings are left out of `files`, and `filesScanned` counts every file,
/// so "every file was clean" and "nothing matched" stay distinguishable.
pub fn scan_report(results: &[FileResult]) -> Value {
    let total = SeverityCounts::total(results);
    let files: Vec<Value> = results
        .iter()
        .filter(|result| !result.violations.is_empty())
        .map(file_json)
        .collect();
    json!({
        "files": files,
        "filesScanned": results.len(),
        "totalScore": total.score(),
        "totalCounts": total.json(),
    })
}

/// A report as two-space-indented JSON text, without a trailing newline.
pub fn render_json(report: &Value) -> String {
    // A `Value` always serializes: its keys are strings and it holds no non-finite numbers.
    serde_json::to_string_pretty(report).expect("a JSON value serializes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::violation::{Hotspot, Rule};

    fn violation(rule: Rule, severity: Severity) -> Violation {
        Violation {
            line: 2,
            column: 4,
            rule,
            severity,
            message: "m".to_owned(),
            hotspots: vec![],
            measure: None,
        }
    }

    #[test]
    fn an_empty_scan_renders_the_published_layout() {
        let expected = "{\n  \"files\": [],\n  \"filesScanned\": 0,\n  \"totalScore\": 0,\n  \"totalCounts\": {\n    \"low\": 0,\n    \"medium\": 0,\n    \"high\": 0\n  }\n}";
        assert_eq!(render_json(&scan_report(&[])), expected);
    }

    #[test]
    fn clean_files_are_counted_but_not_listed() {
        let results = [
            FileResult {
                file_path: "clean.py".to_owned(),
                violations: vec![],
            },
            FileResult {
                file_path: "a.py".to_owned(),
                violations: vec![
                    violation(Rule::Nesting, Severity::High),
                    violation(Rule::Magic, Severity::Medium),
                    violation(Rule::Nesting, Severity::Low),
                ],
            },
        ];

        let report = scan_report(&results);

        assert_eq!(report["filesScanned"], 2);
        assert_eq!(report["totalScore"], 14);
        assert_eq!(report["files"].as_array().unwrap().len(), 1);
        let file = &report["files"][0];
        assert_eq!(file["counts"], json!({ "low": 1, "medium": 1, "high": 1 }));
        assert_eq!(
            serde_json::to_string(&file["byType"]).unwrap(),
            r#"{"magic":1,"nesting":2}"#
        );
        let keys: Vec<&String> = file.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["filePath", "score", "counts", "byType", "violations"]
        );
    }

    #[test]
    fn a_finding_renders_its_names_and_hotspots() {
        let mut finding = violation(Rule::PrimitiveObsession, Severity::Medium);
        finding.hotspots = vec![Hotspot { line: 3, weight: 2 }];

        let rendered = serde_json::to_string(&violation_json(&finding)).unwrap();

        assert_eq!(
            rendered,
            r#"{"line":2,"column":4,"type":"primitive-obsession","severity":"medium","message":"m","hotspots":[{"line":3,"weight":2}]}"#
        );
    }

    #[test]
    fn the_blocking_level_decides_which_counts_fail_a_scan() {
        let only_low = SeverityCounts {
            low: 1,
            medium: 0,
            high: 0,
        };
        assert!(only_low.has_at_or_above(Severity::Low));
        assert!(!only_low.has_at_or_above(Severity::Medium));
        assert!(
            SeverityCounts {
                low: 0,
                medium: 0,
                high: 1
            }
            .has_at_or_above(Severity::High)
        );
    }
}
