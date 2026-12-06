//! # Request
//!
//! One analysis request and its response, as JSON text. Pure: text in, text out.
//!
//! A request names a file and carries its source:
//!
//! ```json
//! { "fileName": "src/a.py", "source": "…", "config": { }, "includeTestFiles": false }
//! ```
//!
//! `config` is a `.esaconfig.json` document and `includeTestFiles` the CLI flag of that name;
//! both are optional. The response is `{ "report": … }` with the CLI's JSON scan report for
//! that one file, or `{ "error": "…" }`.

use esa_core::Grammar;
use esa_core::analyze::analyze;
use esa_core::config::options_from;
use esa_core::options::Options;
use esa_core::report::{FileResult, scan_report};
use serde_json::{Value, json};

const FILE_NAME_KEY: &str = "fileName";
const SOURCE_KEY: &str = "source";
const CONFIG_KEY: &str = "config";
const INCLUDE_TEST_FILES_KEY: &str = "includeTestFiles";

/// The grammar for a file name, when this build holds it.
fn grammar_for(file_name: &str) -> Option<Grammar> {
    Grammar::for_file_name(file_name).filter(|grammar| grammar.compiled().is_some())
}

/// Whether this module can analyze a file of this name.
pub fn handles(file_name: &str) -> bool {
    grammar_for(file_name).is_some()
}

/// The options a request asks for: the built-in defaults, then its configuration document, then
/// its test-file switch.
fn options_of(request: &Value) -> Result<Options, String> {
    let mut options = match request.get(CONFIG_KEY) {
        None | Some(Value::Null) => Options::default(),
        Some(document) => options_from(document)
            .map_err(|problems| format!("Invalid configuration: {}", problems.join("; ")))?,
    };
    let include_test_files = match request.get(INCLUDE_TEST_FILES_KEY) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(include)) => *include,
        Some(_) => return Err(format!("{INCLUDE_TEST_FILES_KEY} must be true or false")),
    };
    options.magic_number.include_test_files = include_test_files;
    options.magic_string.include_test_files = include_test_files;
    options.opaque_boolean.include_test_files = include_test_files;
    Ok(options)
}

fn text_of<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

fn report_for(request_text: &str) -> Result<Value, String> {
    let request: Value = serde_json::from_str(request_text)
        .map_err(|error| format!("The request is not JSON: {error}"))?;
    let file_name = text_of(&request, FILE_NAME_KEY)?;
    let source = text_of(&request, SOURCE_KEY)?;
    let grammar =
        grammar_for(file_name).ok_or_else(|| format!("Unsupported file type: {file_name}"))?;
    let options = options_of(&request)?;
    let violations = analyze(file_name, source, grammar, &options)
        .map_err(|error| format!("Could not analyze {file_name}: {error}"))?;
    Ok(scan_report(&[FileResult {
        file_path: file_name.to_owned(),
        violations,
    }]))
}

/// Answer one request.
///
/// invariant: every request gets a JSON object with exactly one of `report` and `error`; a
/// request that cannot be served is an `error`, never a report without findings.
pub fn respond(request_text: &str) -> String {
    match report_for(request_text) {
        Ok(report) => json!({ "report": report }),
        Err(problem) => json!({ "error": problem }),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "def f(x):\n    if x:\n        return x * 42\n    return x\n";

    fn response(request: Value) -> Value {
        serde_json::from_str(&respond(&request.to_string())).unwrap()
    }

    fn rules_reported(response: &Value) -> Vec<&str> {
        response["report"]["files"][0]["violations"]
            .as_array()
            .map(|violations| {
                violations
                    .iter()
                    .filter_map(|violation| violation["type"].as_str())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn a_request_is_answered_with_the_scan_report_of_its_file() {
        let answer = response(json!({ "fileName": "src/a.py", "source": SOURCE }));
        assert_eq!(answer["report"]["filesScanned"], 1);
        assert_eq!(answer["report"]["files"][0]["filePath"], "src/a.py");
        assert_eq!(rules_reported(&answer), ["magic"]);
    }

    #[test]
    fn the_configuration_document_and_the_test_file_switch_are_applied() {
        let strict = response(json!({
            "fileName": "src/a.py",
            "source": SOURCE,
            "config": { "parameterCount": { "mediumThreshold": 0, "highThreshold": 9 } },
        }));
        assert_eq!(rules_reported(&strict), ["parameters", "magic"]);

        let in_tests = |include| {
            response(json!({
                "fileName": "tests/test_a.py",
                "source": "def test_f():\n    assert f(3) == 42\n",
                "includeTestFiles": include,
            }))
        };
        assert_eq!(rules_reported(&in_tests(false)), [] as [&str; 0]);
        assert_eq!(rules_reported(&in_tests(true)), ["magic", "magic"]);
    }

    #[test]
    fn a_request_that_cannot_be_served_is_an_error_and_not_a_clean_report() {
        let error = |request: Value| response(request)["error"].as_str().unwrap().to_owned();
        assert_eq!(
            error(json!({ "fileName": "notes.txt", "source": "" })),
            "Unsupported file type: notes.txt"
        );
        assert_eq!(
            error(json!({ "fileName": "a.py" })),
            "source must be a string"
        );
        assert!(
            error(json!({ "fileName": "a.py", "source": "", "config": { "nestin": {} } }))
                .starts_with("Invalid configuration: unknown key \"nestin\"")
        );
        assert!(respond("{").contains("The request is not JSON"));
    }

    #[test]
    fn a_module_handles_only_the_languages_built_into_it() {
        assert!(handles("src/a.py"));
        assert!(!handles("notes.txt"));
    }
}
