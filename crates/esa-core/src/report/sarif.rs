//! # SARIF report
//!
//! The findings as a SARIF 2.1.0 log, the format code-scanning tools read.

use serde_json::{Value, json};

use super::FileResult;
use crate::rule::Rule;
use crate::violation::{Severity, Violation};

const SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";
const TOOL_NAME: &str = "Energy State Analyzer";
const TOOL_URI: &str = "https://github.com/cardamomcode/energy-state-analyzer";
/// SARIF counts lines and columns from one; findings count from zero.
const ONE_BASED: usize = 1;

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low => "note",
    }
}

fn rule_json(rule: Rule) -> Value {
    json!({
        "id": rule.id(),
        "name": rule.type_name(),
        "shortDescription": {
            "text": format!("{TOOL_NAME} {} finding", rule.display_name()),
        },
        "helpUri": rule.help_uri(),
    })
}

fn result_json(file_path: &str, violation: &Violation) -> Value {
    let hotspots: Vec<Value> = violation
        .hotspots
        .iter()
        .map(|hotspot| json!({ "line": hotspot.line + ONE_BASED, "weight": hotspot.weight }))
        .collect();
    json!({
        "ruleId": violation.rule.id(),
        "level": level(violation.severity),
        "message": { "text": violation.message },
        "locations": [{
            "physicalLocation": {
                "artifactLocation": { "uri": file_path },
                "region": {
                    "startLine": violation.line + ONE_BASED,
                    "startColumn": violation.column + ONE_BASED,
                },
            },
        }],
        "properties": {
            "energyStateSeverity": violation.severity.name(),
            "hotspots": hotspots,
        },
    })
}

/// The SARIF log for the given files, for a tool of the given version.
///
/// decision: one SARIF rule per kind of finding that occurs, sorted by public name, and the
/// detector's message on every result. Tools can group by a stable rule identifier while a
/// reader still gets the concrete advice.
/// invariant: results are in file order, then in finding order; lines and columns count from
/// one.
pub fn sarif_report(results: &[FileResult], tool_version: &str) -> Value {
    let findings: Vec<(&str, &Violation)> = results
        .iter()
        .flat_map(|result| {
            result
                .violations
                .iter()
                .map(|violation| (result.file_path.as_str(), violation))
        })
        .collect();

    let mut rules: Vec<Rule> = Vec::new();
    for (_, violation) in &findings {
        if !rules.contains(&violation.rule) {
            rules.push(violation.rule);
        }
    }
    rules.sort_by_key(|rule| rule.name());

    json!({
        "$schema": SCHEMA,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": {
                "driver": {
                    "name": TOOL_NAME,
                    "version": tool_version,
                    "informationUri": TOOL_URI,
                    "rules": rules.into_iter().map(rule_json).collect::<Vec<_>>(),
                },
            },
            "results": findings
                .into_iter()
                .map(|(file_path, violation)| result_json(file_path, violation))
                .collect::<Vec<_>>(),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::test_support::{file, finding};
    use crate::violation::Hotspot;

    #[test]
    fn rules_are_listed_once_by_name_and_results_keep_scan_order() {
        let results = [
            file(
                "a.py",
                vec![
                    finding(Rule::Nesting, Severity::High, "deep"),
                    finding(Rule::Magic, Severity::Low, "42"),
                ],
            ),
            file(
                "b.py",
                vec![finding(Rule::Nesting, Severity::Medium, "deep")],
            ),
        ];
        let log = sarif_report(&results, "9.9.9");
        let run = &log["runs"][0];

        let ids: Vec<&str> = run["tool"]["driver"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| rule["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["ESA006", "ESA001"]);
        assert_eq!(run["tool"]["driver"]["version"], "9.9.9");

        let levels: Vec<&str> = run["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|result| result["level"].as_str().unwrap())
            .collect();
        assert_eq!(levels, ["error", "note", "warning"]);
    }

    #[test]
    fn a_result_has_one_based_positions_and_keeps_severity_and_hotspots() {
        let mut found = finding(Rule::ErrorShadowing, Severity::Medium, "broad");
        found.hotspots = vec![Hotspot { line: 3, weight: 2 }];

        assert_eq!(
            serde_json::to_string(&result_json("src/a.py", &found)).unwrap(),
            r#"{"ruleId":"ESA013","level":"warning","message":{"text":"broad"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"src/a.py"},"region":{"startLine":3,"startColumn":5}}}],"properties":{"energyStateSeverity":"medium","hotspots":[{"line":4,"weight":2}]}}"#
        );
        assert_eq!(
            rule_json(Rule::ErrorShadowing)["shortDescription"]["text"],
            "Energy State Analyzer Broad Protected Scope finding"
        );
    }
}
