//! # Hotspots
//!
//! The history requests of the hotspots module, as JSON text. Pure: text in, text out. The host
//! runs `git` and scans the files; this module says what to ask `git` and ranks what came back,
//! so the editor reads a history exactly as the command line does (`esa_core::report::history`).
//!
//! A request has an `action`. `logArguments` asks for the arguments to give `git`:
//!
//! ```json
//! { "action": "logArguments", "since": "6.months" }
//! ```
//!
//! and is answered `{ "arguments": ["log", "--since=6.months", …], "windowArguments": […] }`.
//! `checkWindow` carries what `git` printed for `windowArguments` and the host's clock, in seconds
//! since the Unix epoch:
//!
//! ```json
//! { "action": "checkWindow", "since": "6.months", "output": "--max-age=…", "now": 1765756800 }
//! ```
//!
//! and is answered `{ "namesWindow": true }`, or with an error when `git` read `since` as the
//! present. `candidates` carries the output of the `git log` command, with the `prefix`,
//! `ignoredRevisions` and limits of `rank` below, and is answered `{ "files": ["a.py", …] }`: the
//! files with enough churn to be a hotspot, so that the host analyzes no others. `rank` carries the
//! same output and the scanned files:
//!
//! ```json
//! { "action": "rank", "since": "6.months", "log": "…", "prefix": "sub/",
//!   "ignoredRevisions": "…", "minCommits": 2, "maxFilesPerCommit": 50,
//!   "files": [{ "filePath": "a.py", "violations": [{ "type": "nesting", "severity": "high" }] }] }
//! ```
//!
//! `prefix` (the path from the repository's root to the directory the file paths are from, ending
//! in `/`) and `ignoredRevisions` (the text of `.git-blame-ignore-revs`) are optional, and so are the
//! two limits. The answer is `{ "report": … }` with the CLI's hotspots report, listing every hotspot,
//! or `{ "error": "…" }`.

use std::collections::BTreeSet;

use esa_core::report::SeverityCounts;
use esa_core::report::file_limit::FileLimit;
use esa_core::report::history::{
    Counting, History, ignored_revisions, log_arguments, names_window, read_history,
    window_arguments,
};
use esa_core::report::hotspots::{
    ScoredFile, TopFinding, Window, changed_enough, hotspots_of, hotspots_report,
};
use esa_core::violation::{Rule, Severity};
use serde_json::{Value, json};

const DEFAULT_MIN_COMMITS: usize = 2;
const DEFAULT_MAX_FILES_PER_COMMIT: usize = 50;

fn text_of<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

/// An optional text, which is empty when absent.
fn optional_text<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    match request.get(key) {
        None | Some(Value::Null) => Ok(""),
        Some(_) => text_of(request, key),
    }
}

/// An optional positive count, or its default when absent.
fn count_of(request: &Value, key: &str, default: usize) -> Result<usize, String> {
    match request.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .filter(|count| *count > 0)
            .and_then(|count| usize::try_from(count).ok())
            .ok_or_else(|| format!("{key} must be a positive integer")),
    }
}

/// A scanned file as the host describes it: its path and the type and severity of each finding.
///
/// invariant: an unknown type or severity is an error, so a host that spells one differently is
/// told, and is not answered with a ranking that leaves the finding out.
fn scored_file(file: &Value) -> Result<ScoredFile, String> {
    let file_path = text_of(file, "filePath")?.to_owned();
    let findings = file
        .get("violations")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{file_path}: violations must be a list"))?;
    let mut counts = SeverityCounts::default();
    let mut top: Option<TopFinding> = None;
    for finding in findings {
        let rule = Rule::from_name(text_of(finding, "type")?)
            .ok_or_else(|| format!("{file_path}: unknown finding type {}", finding["type"]))?;
        let severity = Severity::from_name(text_of(finding, "severity")?)
            .ok_or_else(|| format!("{file_path}: unknown severity {}", finding["severity"]))?;
        match severity {
            Severity::Low => counts.low += 1,
            Severity::Medium => counts.medium += 1,
            Severity::High => counts.high += 1,
        }
        if top.as_ref().is_none_or(|found| severity > found.severity) {
            top = Some(TopFinding {
                rule: rule.name(),
                severity,
            });
        }
    }
    Ok(ScoredFile {
        file_path,
        score: counts.score(),
        top_finding: top,
    })
}

/// The history a request carries, counted as it asks, and its fewest commits for a hotspot.
fn counted_history(request: &Value) -> Result<(History, usize), String> {
    let ignored: BTreeSet<String> = ignored_revisions(optional_text(request, "ignoredRevisions")?);
    let min_commits = count_of(request, "minCommits", DEFAULT_MIN_COMMITS)?;
    let history = read_history(
        text_of(request, "log")?,
        &Counting {
            prefix: optional_text(request, "prefix")?,
            max_files_per_commit: count_of(
                request,
                "maxFilesPerCommit",
                DEFAULT_MAX_FILES_PER_COMMIT,
            )?,
            ignored: &ignored,
        },
    );
    Ok((history, min_commits))
}

/// The files with enough churn to be a hotspot, which are the only ones worth analyzing.
fn candidates(request: &Value) -> Result<Value, String> {
    let (history, min_commits) = counted_history(request)?;
    let files: Vec<&String> = history
        .files
        .keys()
        .filter(|path| changed_enough(&history.files, path, min_commits))
        .collect();
    Ok(json!({ "files": files }))
}

fn rank(request: &Value) -> Result<Value, String> {
    let since = text_of(request, "since")?;
    let (history, min_commits) = counted_history(request)?;
    let files = request
        .get("files")
        .and_then(Value::as_array)
        .ok_or("files must be a list")?
        .iter()
        .map(scored_file)
        .collect::<Result<Vec<_>, _>>()?;
    let found = hotspots_of(&files, &history.files, min_commits);
    let window = Window {
        since: since.to_owned(),
        min_commits,
        commits: history.commits,
        commits_skipped: history.commits_skipped,
    };
    Ok(json!({ "report": hotspots_report(&found, &window, FileLimit::Every) }))
}

/// Refuse a window that cannot hold a commit, as the command line does.
fn check_window(request: &Value) -> Result<Value, String> {
    let since = text_of(request, "since")?;
    let now = request
        .get("now")
        .and_then(Value::as_u64)
        .ok_or("now must be a whole number of seconds")?;
    if names_window(text_of(request, "output")?, now) {
        return Ok(json!({ "namesWindow": true }));
    }
    Err(format!(
        "\"{since}\" names no window of history: git read it as the present. Write it as, for \
         example, 6.months or 2025-06-01."
    ))
}

fn answer(request_text: &str) -> Result<Value, String> {
    let request: Value = serde_json::from_str(request_text)
        .map_err(|error| format!("The request is not JSON: {error}"))?;
    match text_of(&request, "action")? {
        "logArguments" => {
            let since = text_of(&request, "since")?;
            Ok(json!({
                "arguments": log_arguments(since),
                "windowArguments": window_arguments(since),
            }))
        }
        "checkWindow" => check_window(&request),
        "candidates" => candidates(&request),
        "rank" => rank(&request),
        other => Err(format!(
            "Unknown action \"{other}\" (expected logArguments, checkWindow, candidates or rank)"
        )),
    }
}

/// Answer one request.
pub fn respond(request_text: &str) -> String {
    let response = answer(request_text).unwrap_or_else(|error| json!({ "error": error }));
    serde_json::to_string(&response).expect("a JSON value serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: &Value) -> Value {
        serde_json::from_str(&respond(&request.to_string())).unwrap()
    }

    fn error(request: &Value) -> String {
        ask(request)["error"].as_str().unwrap().to_owned()
    }

    fn log() -> String {
        [
            "\u{1}bb",
            "\n1\t1\tsub/a.py",
            "1\t1\tsub/b.py",
            "\u{1}aa",
            "\n1\t1\tsub/a.py",
            "",
        ]
        .join("\0")
    }

    fn files() -> Value {
        json!([
            { "filePath": "a.py", "violations": [
                { "type": "nesting", "severity": "medium" },
                { "type": "magic", "severity": "low" }] },
            { "filePath": "b.py", "violations": [{ "type": "nesting", "severity": "high" }] },
            { "filePath": "clean.py", "violations": [] },
        ])
    }

    #[test]
    fn the_arguments_for_git_come_from_the_core() {
        let answer = ask(&json!({ "action": "logArguments", "since": "3.months" }));
        assert_eq!(answer["arguments"][0], "log");
        assert_eq!(answer["arguments"][1], "--since=3.months");
    }

    #[test]
    fn a_window_git_reads_as_the_present_is_refused() {
        let check = |output: &str| {
            ask(&json!({
                "action": "checkWindow", "since": "6.mnths", "output": output, "now": 100,
            }))
        };
        assert_eq!(check("--max-age=50\n")["namesWindow"], true);
        assert!(
            check("--max-age=100\n")["error"]
                .as_str()
                .unwrap()
                .contains("names no window")
        );
    }

    #[test]
    fn a_log_and_files_are_ranked_from_the_directory_the_files_are_named_from() {
        let answer = ask(&json!({
            "action": "rank", "since": "6.months", "log": log(), "prefix": "sub/",
            "files": files(),
        }));
        let report = &answer["report"];
        assert_eq!(report["commitsScanned"], 2);
        assert_eq!(report["hotspotsFound"], 1);
        assert_eq!(report["hotspots"][0]["filePath"], "a.py");
        assert_eq!(report["hotspots"][0]["commits"], 2);
        assert_eq!(report["hotspots"][0]["score"], 5);
        assert_eq!(report["hotspots"][0]["hotspot"], 10);
        assert_eq!(report["hotspots"][0]["topFinding"]["type"], "nesting");
        assert_eq!(report["hotspots"][0]["topFinding"]["severity"], "medium");
    }

    #[test]
    fn the_candidates_are_the_files_with_enough_churn() {
        let request = |min_commits: usize| {
            json!({
                "action": "candidates", "log": log(), "prefix": "sub/", "minCommits": min_commits,
            })
        };
        assert_eq!(ask(&request(2))["files"], json!(["a.py"]));
        assert_eq!(ask(&request(1))["files"], json!(["a.py", "b.py"]));
    }

    #[test]
    fn the_limits_and_ignored_revisions_apply() {
        let ignored = format!("{}\n", "b".repeat(40));
        let log = log().replace("bb", &"b".repeat(40));
        let answer = ask(&json!({
            "action": "rank", "since": "6.months", "log": log, "prefix": "sub/",
            "files": files(), "ignoredRevisions": ignored, "minCommits": 1,
        }));
        assert_eq!(answer["report"]["commitsSkipped"], 1);
        assert_eq!(answer["report"]["hotspots"][0]["commits"], 1);
        let bulk = ask(&json!({
            "action": "rank", "since": "6.months", "log": self::log(), "prefix": "sub/",
            "files": files(), "maxFilesPerCommit": 1,
        }));
        assert_eq!(bulk["report"]["commitsSkipped"], 1);
    }

    #[test]
    fn a_request_that_cannot_be_read_is_answered_with_an_error() {
        assert!(respond("{").contains("The request is not JSON"));
        assert_eq!(error(&json!({})), "action must be a string");
        assert!(error(&json!({ "action": "go" })).starts_with("Unknown action \"go\""));
        assert_eq!(
            error(
                &json!({ "action": "rank", "since": "1.year", "log": "", "files": [
                { "filePath": "a.py", "violations": [{ "type": "nestin", "severity": "low" }] }
            ] })
            ),
            "a.py: unknown finding type \"nestin\""
        );
        assert_eq!(
            error(
                &json!({ "action": "rank", "since": "1.year", "log": "", "files": [],
                "minCommits": 0 })
            ),
            "minCommits must be a positive integer"
        );
    }
}
