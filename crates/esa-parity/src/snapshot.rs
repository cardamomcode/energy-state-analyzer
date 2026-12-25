//! # Snapshot
//!
//! A snapshot is one analyzer run rendered as named text documents. The same function renders the
//! reference implementation when golden files are written and the implementation under test when
//! they are checked, so two runs agree exactly when their snapshots are equal.
//!
//! Everything here is a pure function of the run's output; reading and writing documents lives in
//! `golden`.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::manifest::ReportFormat;
use crate::path::RelativePath;

/// What one analyzer process produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub exit_code: i32,
    pub stdout: String,
}

/// Document name (slash-separated, relative to the case's golden directory) to document text.
pub type Snapshot = BTreeMap<String, String>;

/// The document holding the run-level facts: exit code and, for JSON reports, the scan totals.
pub const RUN_DOCUMENT: &str = "_run.json";

/// Placeholder written over the analyzer's own version number in a SARIF report.
const VERSION_PLACEHOLDER: &str = "<version>";

/// Render a run as documents.
///
/// A JSON report becomes one document per reported file, named `<filePath>.json`, plus the run
/// document. The other formats become a single report document plus the run document, and so
/// does the JSON report of a duplicates run.
///
/// decision: JSON reports are split per file rather than stored whole — a build that holds one
/// language can then match that language's documents, and a change to one fixture touches one
/// golden file.
/// decision: JSON documents are re-serialized with key order preserved rather than stored as raw
/// bytes — key order and values are part of the pinned contract, string escaping and number
/// spelling are not.
pub fn snapshot(format: ReportFormat, outcome: &Outcome) -> Result<Snapshot, String> {
    match format {
        ReportFormat::Json => per_file_documents(outcome),
        ReportFormat::Md => Ok(whole_report("report.md", outcome.stdout.clone(), outcome)),
        ReportFormat::Human => Ok(whole_report(
            "report.human.md",
            outcome.stdout.clone(),
            outcome,
        )),
        ReportFormat::Sarif => {
            let report = without_tool_version(parse_json(&outcome.stdout)?);
            Ok(whole_report("report.sarif", pretty(&report), outcome))
        }
    }
}

fn whole_report(name: &str, text: String, outcome: &Outcome) -> Snapshot {
    let run = json!({ "exitCode": outcome.exit_code });
    Snapshot::from([
        (name.to_owned(), text),
        (RUN_DOCUMENT.to_owned(), pretty(&run)),
    ])
}

fn per_file_documents(outcome: &Outcome) -> Result<Snapshot, String> {
    let Value::Object(mut report) = parse_json(&outcome.stdout)? else {
        return Err("the JSON report is not an object".to_owned());
    };
    if is_duplicates_report(&report) {
        let text = pretty(&Value::Object(report));
        return Ok(whole_report(DUPLICATES_DOCUMENT, text, outcome));
    }
    let Some(Value::Array(files)) = report.shift_remove("files") else {
        return Err("the JSON report has no \"files\" array".to_owned());
    };

    let mut run = Map::new();
    run.insert("exitCode".to_owned(), json!(outcome.exit_code));
    run.extend(report);

    let mut documents = Snapshot::from([(RUN_DOCUMENT.to_owned(), pretty(&Value::Object(run)))]);
    for file in &files {
        let name = format!("{}.json", reported_path(file)?);
        if documents.insert(name.clone(), pretty(file)).is_some() {
            return Err(format!("the JSON report lists {name:?} twice"));
        }
    }
    Ok(documents)
}

/// The document holding the JSON report of a duplicates run.
const DUPLICATES_DOCUMENT: &str = "duplicates.json";

/// Whether a JSON report is that of a duplicates run: a list of groups, and no list of files.
///
/// decision: kept as one document. A group names several files, so it belongs to none of them,
/// and the list is short where a scan's is every file of the corpus.
fn is_duplicates_report(report: &Map<String, Value>) -> bool {
    !report.contains_key("files") && matches!(report.get("groups"), Some(Value::Array(_)))
}

/// The path a report entry names, checked to stay inside the golden directory.
fn reported_path(file: &Value) -> Result<RelativePath, String> {
    file.get("filePath")
        .and_then(Value::as_str)
        .ok_or_else(|| "a reported file has no \"filePath\" string".to_owned())
        .and_then(RelativePath::try_from)
}

/// Replace `runs[].tool.driver.version` with a placeholder.
///
/// decision: the analyzer's own version is the one field that changes with every release without
/// any change in behavior, so it is masked instead of forcing a golden update per release.
fn without_tool_version(mut report: Value) -> Value {
    let runs = report.get_mut("runs").and_then(Value::as_array_mut);
    for run in runs.into_iter().flatten() {
        if let Some(version) = run.pointer_mut("/tool/driver/version") {
            *version = json!(VERSION_PLACEHOLDER);
        }
    }
    report
}

fn parse_json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| format!("the report is not valid JSON: {error}"))
}

/// Two-space-indented JSON with a trailing newline.
fn pretty(value: &Value) -> String {
    // A `Value` always serializes: its keys are strings and it holds no non-finite numbers.
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value serializes");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(exit_code: i32, stdout: &str) -> Outcome {
        Outcome {
            exit_code,
            stdout: stdout.to_owned(),
        }
    }

    #[test]
    fn a_json_report_becomes_one_document_per_file_plus_the_run_totals() {
        let report = r#"{"files":[{"filePath":"python/a.py","score":4,"violations":[]}],
            "filesScanned":3,"totalScore":4}"#;
        let documents = snapshot(ReportFormat::Json, &outcome(1, report)).unwrap();

        assert_eq!(
            documents.keys().collect::<Vec<_>>(),
            ["_run.json", "python/a.py.json"]
        );
        assert_eq!(
            documents["_run.json"],
            "{\n  \"exitCode\": 1,\n  \"filesScanned\": 3,\n  \"totalScore\": 4\n}\n"
        );
        assert!(
            documents["python/a.py.json"]
                .starts_with("{\n  \"filePath\": \"python/a.py\",\n  \"score\": 4")
        );
    }

    #[test]
    fn the_json_report_of_a_duplicates_run_is_one_document() {
        let report = r#"{"minTokens":30,"groups":[{"tokens":40,"copies":[]}]}"#;
        let documents = snapshot(ReportFormat::Json, &outcome(0, report)).unwrap();

        assert_eq!(
            documents.keys().collect::<Vec<_>>(),
            ["_run.json", "duplicates.json"]
        );
        assert!(documents["duplicates.json"].starts_with("{\n  \"minTokens\": 30,"));
    }

    #[test]
    fn a_reported_path_outside_the_corpus_is_an_error() {
        let report = r#"{"files":[{"filePath":"../../etc/passwd"}]}"#;
        assert!(snapshot(ReportFormat::Json, &outcome(0, report)).is_err());
    }

    #[test]
    fn a_file_reported_twice_is_an_error() {
        let report = r#"{"files":[{"filePath":"a.py"},{"filePath":"a.py"}]}"#;
        assert!(
            snapshot(ReportFormat::Json, &outcome(0, report))
                .unwrap_err()
                .contains("twice")
        );
    }

    #[test]
    fn output_that_is_not_a_report_is_an_error() {
        assert!(snapshot(ReportFormat::Json, &outcome(1, "boom")).is_err());
        assert!(snapshot(ReportFormat::Json, &outcome(0, "[]")).is_err());
        assert!(snapshot(ReportFormat::Json, &outcome(0, "{}")).is_err());
        assert!(snapshot(ReportFormat::Sarif, &outcome(0, "")).is_err());
    }

    #[test]
    fn a_text_report_is_kept_byte_for_byte() {
        let documents = snapshot(ReportFormat::Md, &outcome(0, "# Report\n\n| a |\n")).unwrap();
        assert_eq!(documents["report.md"], "# Report\n\n| a |\n");
        assert_eq!(documents["_run.json"], "{\n  \"exitCode\": 0\n}\n");
    }

    #[test]
    fn sarif_reports_differing_only_by_tool_version_have_the_same_snapshot() {
        let sarif = |version: &str| {
            format!(
                r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"x","version":"{version}"}}}}}}]}}"#
            )
        };
        let old = snapshot(ReportFormat::Sarif, &outcome(0, &sarif("1.1.0"))).unwrap();
        let new = snapshot(ReportFormat::Sarif, &outcome(0, &sarif("2.0.0"))).unwrap();

        assert_eq!(old, new);
        assert!(old["report.sarif"].contains("\"version\": \"2.1.0\""));
    }
}
