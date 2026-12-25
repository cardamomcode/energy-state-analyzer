//! # Duplicates
//!
//! One duplicates request and its response, as JSON text. Pure: text in, text out.
//!
//! A request carries every file to compare, with its text:
//!
//! ```json
//! { "files": [{ "fileName": "src/a.py", "projectPath": "a.py", "source": "…" }],
//!   "minTokens": 30, "minCopies": 3, "includeTestFiles": false, "top": 20 }
//! ```
//!
//! `fileName` is what the report calls the file. `projectPath` is the file's path from the root
//! of its project, which decides whether it is a test file; it is the `fileName` when absent.
//! `minTokens`, `minCopies` and `includeTestFiles` are the command line's flags of those names
//! and optional, as is `top`, the most groups to answer with; every group is answered without
//! it.
//!
//! The response is `{ "report": …, "skipped": [{ "fileName": "…", "reason": "…" }] }`, with the
//! command line's JSON duplicates report over the files that could be read, or
//! `{ "error": "…" }`.
//!
//! decision: one request holds every file, and the module keeps nothing between requests, as
//! with an analysis request. Copies are found by comparing all files with each other, so there
//! is no answer for one file at a time.
//! tradeoff: the text of every file is in the module's memory at once, and the host waits for
//! the whole comparison in one call. A host bounds how many files it sends.
//! decision: a module compares the files of its own language. Code in two languages is never a
//! copy of each other, so a host that sends each module its files and puts the reports together
//! loses nothing.

use std::borrow::Cow;
use std::collections::HashMap;
use std::convert::Infallible;

use esa_core::analyze::SourceFile;
use esa_core::duplicates::{
    CompareError, FileFragments, Settings, compare, fragments, is_compared,
};
use esa_core::report::duplicates::{Compared, duplicates_report};
use serde_json::{Value, json};

use crate::request::grammar_for;

const FILES_KEY: &str = "files";
const MIN_TOKENS_KEY: &str = "minTokens";
const MIN_COPIES_KEY: &str = "minCopies";
const INCLUDE_TEST_FILES_KEY: &str = "includeTestFiles";
const TOP_KEY: &str = "top";

/// Every key a request may hold.
const REQUEST_KEYS: [&str; 5] = [
    FILES_KEY,
    MIN_TOKENS_KEY,
    MIN_COPIES_KEY,
    INCLUDE_TEST_FILES_KEY,
    TOP_KEY,
];

const FILE_NAME_KEY: &str = "fileName";
const PROJECT_PATH_KEY: &str = "projectPath";
const SOURCE_KEY: &str = "source";

/// The fewest copies that are a group at all.
const FEWEST_COPIES: u64 = 2;

fn text_of<'a>(holder: &'a Value, key: &str) -> Result<&'a str, String> {
    holder
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

/// An optional count of at least `fewest`, or `None` when absent.
fn count_of(request: &Value, key: &str, fewest: u64) -> Result<Option<usize>, String> {
    match request.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .filter(|count| *count >= fewest)
            .and_then(|count| usize::try_from(count).ok())
            .map(Some)
            .ok_or_else(|| format!("{key} must be a whole number of at least {fewest}")),
    }
}

/// What counts as a duplicate in a request: the command line's defaults, then what it names.
fn settings_of(request: &Value) -> Result<Settings, String> {
    let defaults = Settings::default();
    let include_test_files = match request.get(INCLUDE_TEST_FILES_KEY) {
        None | Some(Value::Null) => defaults.include_test_files,
        Some(Value::Bool(include)) => *include,
        Some(_) => return Err(format!("{INCLUDE_TEST_FILES_KEY} must be true or false")),
    };
    Ok(Settings {
        min_tokens: count_of(request, MIN_TOKENS_KEY, 1)?.unwrap_or(defaults.min_tokens),
        min_copies: count_of(request, MIN_COPIES_KEY, FEWEST_COPIES)?
            .unwrap_or(defaults.min_copies),
        include_test_files,
    })
}

/// Refuse a request that is not an object or holds a key no request has, as an analysis request
/// is refused.
fn check_shape(request: &Value) -> Result<(), String> {
    let Some(members) = request.as_object() else {
        return Err("The request must be a JSON object".to_owned());
    };
    match members
        .keys()
        .find(|key| !REQUEST_KEYS.contains(&key.as_str()))
    {
        Some(unknown) => Err(format!(
            "Unknown request key \"{unknown}\" (expected one of: {})",
            REQUEST_KEYS.join(", ")
        )),
        None => Ok(()),
    }
}

/// A file of a request.
struct Sent<'request> {
    name: &'request str,
    /// The path that says whether it is a test file.
    project_path: &'request str,
    text: &'request str,
}

fn sent(file: &Value) -> Result<Sent<'_>, String> {
    let name = text_of(file, FILE_NAME_KEY)?;
    Ok(Sent {
        name,
        project_path: match file.get(PROJECT_PATH_KEY) {
            None | Some(Value::Null) => name,
            Some(_) => text_of(file, PROJECT_PATH_KEY)?,
        },
        text: text_of(file, SOURCE_KEY)?,
    })
}

/// The files of a request that were read, and those that were not.
#[derive(Default)]
struct Read<'request> {
    /// The pieces of each file that is compared.
    fragments: Vec<FileFragments>,
    /// The text of each of those files, by its name.
    texts: HashMap<&'request str, &'request str>,
    /// The files that are not compared, each with why.
    skipped: Vec<Value>,
}

impl<'request> Read<'request> {
    fn skip(&mut self, file: &Sent, reason: String) {
        self.skipped
            .push(json!({ FILE_NAME_KEY: file.name, "reason": reason }));
    }

    /// Read one file.
    ///
    /// invariant: a file this module cannot read is skipped with the reason, and the others are
    /// still compared, as a view of many files ranks what could be read.
    /// invariant: a test file that the request leaves out is neither compared nor skipped.
    /// invariant: of two files with one name the first is compared, so a copy is never counted
    /// against itself.
    fn add(&mut self, file: Sent<'request>, settings: &Settings) {
        let Some(grammar) = grammar_for(file.name) else {
            return self.skip(&file, format!("Unsupported file type: {}", file.name));
        };
        if !is_compared(file.project_path, settings) {
            return;
        }
        if self.texts.contains_key(file.name) {
            return self.skip(&file, "The request names this file twice".to_owned());
        }
        let source = SourceFile {
            name: file.project_path,
            text: file.text,
        };
        match fragments(source, grammar, settings) {
            Ok(pieces) => {
                self.texts.insert(file.name, file.text);
                self.fragments.push(FileFragments {
                    file: file.name.to_owned(),
                    grammar,
                    fragments: pieces,
                });
            }
            Err(error) => self.skip(&file, error.to_string()),
        }
    }
}

fn answer(request_text: &str) -> Result<Value, String> {
    let request: Value = serde_json::from_str(request_text)
        .map_err(|error| format!("The request is not JSON: {error}"))?;
    check_shape(&request)?;
    let settings = settings_of(&request)?;
    let top = count_of(&request, TOP_KEY, 1)?;
    let files = request
        .get(FILES_KEY)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{FILES_KEY} must be a list"))?;

    let mut read = Read::default();
    for file in files {
        read.add(sent(file)?, &settings);
    }
    let texts = &read.texts;
    let text_of = |name: &str| -> Result<Cow<'_, str>, Infallible> {
        // invariant: only the files that were compared are asked for, and each has its text.
        Ok(Cow::Borrowed(texts.get(name).copied().unwrap_or_default()))
    };
    let shown = |found: usize| top.map_or(found, |most| most.min(found));
    let found =
        compare(&read.fragments, &settings, shown, text_of).map_err(|error| match error {
            CompareError::Read(never) => match never {},
            CompareError::Analysis { file, error } => format!("Could not analyze {file}: {error}"),
        })?;
    let summary = Compared {
        files: read.fragments.len(),
        groups: found.groups,
        settings,
    };
    Ok(json!({
        "report": duplicates_report(&found.shown, &summary),
        "skipped": read.skipped,
    }))
}

/// Answer one request.
///
/// invariant: every request gets a JSON object with either `report` and `skipped`, or `error`.
pub fn respond(request_text: &str) -> String {
    match answer(request_text) {
        Ok(response) => response,
        Err(problem) => json!({ "error": problem }),
    }
    .to_string()
}

/// The requests are Python, so these run in a build that holds Python.
#[cfg(all(test, feature = "python"))]
mod tests {
    use super::*;

    /// A function of more than 30 tokens that is named after what it adds up.
    fn copy(value: &str) -> String {
        format!(
            "def total_{value}({value}, limit):\n    total = 0\n    for item in {value}:\n        \
             if item > limit:\n            total = total + item * 2\n        else:\n            \
             total = total - item\n    return total\n"
        )
    }

    /// The files of a request, each a name with its text.
    fn files(sent: &[(&str, String)]) -> Vec<Value> {
        sent.iter()
            .map(|(name, source)| json!({ "fileName": name, "source": source }))
            .collect()
    }

    fn response(request: Value) -> Value {
        serde_json::from_str(&respond(&request.to_string())).unwrap()
    }

    fn three_copies() -> Vec<(&'static str, String)> {
        vec![
            ("a.py", copy("orders")),
            ("b.py", copy("invoices")),
            ("c.py", copy("refunds")),
        ]
    }

    #[test]
    fn copies_in_three_files_are_one_group_with_what_they_disagree_on() {
        let response = response(json!({ "files": files(&three_copies()) }));

        let report = &response["report"];
        assert_eq!(report["filesCompared"], 3);
        assert_eq!(report["groupsFound"], 1);
        let group = &report["groups"][0];
        let files: Vec<&str> = group["copies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|copy| copy["filePath"].as_str().unwrap())
            .collect();
        assert_eq!(files, ["a.py", "b.py", "c.py"]);
        assert_eq!(
            group["differences"],
            json!([
                ["total_orders", "total_invoices", "total_refunds"],
                ["orders", "invoices", "refunds"]
            ])
        );
        assert_eq!(response["skipped"], json!([]));
    }

    #[test]
    fn the_settings_of_a_request_decide_what_is_a_group() {
        let two = files(&three_copies()[..2]);

        let by_default = response(json!({ "files": two }));
        let of_two = response(json!({ "files": two, "minCopies": 2 }));
        let of_long = response(json!({ "files": files(&three_copies()), "minTokens": 500 }));

        assert_eq!(by_default["report"]["groupsFound"], 0);
        assert_eq!(of_two["report"]["groupsFound"], 1);
        assert_eq!(of_two["report"]["minCopies"], 2);
        assert_eq!(of_long["report"]["groupsFound"], 0);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_skipped_and_the_others_are_compared() {
        let mut sent = three_copies();
        sent.push(("d.cobol", "MOVE 1 TO X.".to_owned()));
        sent.push(("a.py", "x = 1\n".to_owned()));

        let response = response(json!({ "files": files(&sent) }));

        assert_eq!(response["report"]["filesCompared"], 3);
        assert_eq!(response["report"]["groupsFound"], 1);
        assert_eq!(
            response["skipped"],
            json!([
                { "fileName": "d.cobol", "reason": "Unsupported file type: d.cobol" },
                { "fileName": "a.py", "reason": "The request names this file twice" },
            ])
        );
    }

    #[test]
    fn test_files_are_compared_only_when_asked_for() {
        let mut files = files(&three_copies());
        files[2]["projectPath"] = json!("tests/test_c.py");

        let without = response(json!({ "files": files }));
        let with = response(json!({ "files": files, "includeTestFiles": true }));

        assert_eq!(without["report"]["filesCompared"], 2);
        assert_eq!(without["skipped"], json!([]));
        assert_eq!(with["report"]["groupsFound"], 1);
        assert_eq!(with["report"]["groups"][0]["copies"][2]["filePath"], "c.py");
    }

    #[test]
    fn top_bounds_the_groups_answered_and_not_the_groups_counted() {
        let mut sent = three_copies();
        for (name, value) in [("d.py", "rows"), ("e.py", "lines"), ("f.py", "cells")] {
            let other = copy(value).replace("item * 2", "item // 3 + limit % 7");
            sent.push((name, other.replace("total - item", "total * item - 1")));
        }
        let files = files(&sent);

        let all = response(json!({ "files": files }));
        let first = response(json!({ "files": files, "top": 1 }));

        assert_eq!(all["report"]["groups"].as_array().unwrap().len(), 2);
        assert_eq!(first["report"]["groupsFound"], 2);
        assert_eq!(first["report"]["groups"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_request_that_cannot_be_served_is_an_error() {
        for (request, problem) in [
            (json!([]), "The request must be a JSON object"),
            (json!({}), "files must be a list"),
            (
                json!({ "files": [], "minCopies": 1 }),
                "minCopies must be a whole number of at least 2",
            ),
            (
                json!({ "files": [], "minTokens": 0 }),
                "minTokens must be a whole number of at least 1",
            ),
            (
                json!({ "files": [{ "fileName": "a.py" }] }),
                "source must be a string",
            ),
            (
                json!({ "files": [], "includeTests": true }),
                "Unknown request key \"includeTests\" (expected one of: files, minTokens, \
                 minCopies, includeTestFiles, top)",
            ),
        ] {
            assert_eq!(response(request), json!({ "error": problem }));
        }
    }
}
