//! # Request
//!
//! One analysis request and its response, as JSON text. Pure: text in, text out.
//!
//! A request names a file and carries its source:
//!
//! ```json
//! { "fileName": "src/a.py", "source": "…", "config": { }, "includeTestFiles": false,
//!   "disabled": ["nesting", "magicString"], "enabled": ["impedanceMismatch"] }
//! ```
//!
//! `config` is a `.esaconfig.json` document, `includeTestFiles` the CLI flag of that name,
//! `disabled` the checks an editor has switched off, and `enabled` the checks that are off by
//! default and that it has switched on, both by the names of their settings (`SWITCHES`); all
//! four are optional. The response is `{ "report": … }` with the CLI's JSON scan report for
//! that one file, or `{ "error": "…" }`.

use esa_core::Grammar;
use esa_core::analyze::{SourceFile, analyze};
use esa_core::config::options_from;
use esa_core::options::{Options, RuleSelection};
use esa_core::report::{FileResult, scan_report};
use esa_core::violation::Rule;
use serde_json::{Value, json};

const FILE_NAME_KEY: &str = "fileName";
const SOURCE_KEY: &str = "source";
const CONFIG_KEY: &str = "config";
const INCLUDE_TEST_FILES_KEY: &str = "includeTestFiles";
const DISABLED_KEY: &str = "disabled";
const ENABLED_KEY: &str = "enabled";

/// Every key a request may hold.
const REQUEST_KEYS: [&str; 6] = [
    FILE_NAME_KEY,
    SOURCE_KEY,
    CONFIG_KEY,
    INCLUDE_TEST_FILES_KEY,
    DISABLED_KEY,
    ENABLED_KEY,
];

/// What switching a check off does to the options.
#[derive(Clone, Copy)]
enum Switch {
    Rule(Rule),
    MagicNumbers,
    MagicStrings,
}

/// The checks a host can switch off, by the name of the editor setting and configuration
/// section each has.
///
/// decision: the names are the settings' names and not the rules' names, because the two do not
/// map one to one: the `magic` rule has a switch for numbers and one for strings.
const SWITCHES: [(&str, Switch); 15] = [
    ("nesting", Switch::Rule(Rule::Nesting)),
    ("cyclomaticComplexity", Switch::Rule(Rule::Complexity)),
    ("cognitiveComplexity", Switch::Rule(Rule::Cognitive)),
    ("coherence", Switch::Rule(Rule::Coherence)),
    ("parameterCount", Switch::Rule(Rule::Parameters)),
    ("inversion", Switch::Rule(Rule::Inversion)),
    ("primitiveObsession", Switch::Rule(Rule::PrimitiveObsession)),
    ("matchOpportunity", Switch::Rule(Rule::MatchOpportunity)),
    ("logicalControlFlow", Switch::Rule(Rule::LogicalControlFlow)),
    ("opaqueBoolean", Switch::Rule(Rule::OpaqueBoolean)),
    ("parseDontValidate", Switch::Rule(Rule::ParseDontValidate)),
    ("oversizedBlock", Switch::Rule(Rule::OversizedBlock)),
    ("impedanceMismatch", Switch::Rule(Rule::ImpedanceMismatch)),
    ("magicNumber", Switch::MagicNumbers),
    ("magicString", Switch::MagicStrings),
];

/// The switches a request names under a key: those it turns off (`disabled`), or the opt-in
/// checks it turns on (`enabled`).
///
/// invariant: an unknown name is an error, so a misspelled switch cannot leave a check running
/// unnoticed.
fn switches_of(request: &Value, key: &str) -> Result<Vec<Switch>, String> {
    let names = match request.get(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(names)) => names,
        Some(_) => return Err(format!("{key} must be a list of names")),
    };
    names
        .iter()
        .map(|name| {
            SWITCHES
                .iter()
                .find(|(known, _)| name.as_str() == Some(known))
                .map(|(_, switch)| *switch)
                .ok_or_else(|| format!("{key} names an unknown check: {name}"))
        })
        .collect()
}

/// The grammar for a file name, when this build holds it.
pub(crate) fn grammar_for(file_name: &str) -> Option<Grammar> {
    Grammar::for_file_name(file_name).filter(|grammar| grammar.compiled().is_some())
}

/// Whether this module can analyze a file of this name.
pub fn handles(file_name: &str) -> bool {
    grammar_for(file_name).is_some()
}

/// The options a request asks for: the built-in defaults, then its configuration document, then
/// its test-file switch, the checks it turns off, and the opt-in checks it turns on.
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
    options.include_test_files(include_test_files);

    let mut rules_off = std::collections::BTreeSet::new();
    for switch in switches_of(request, DISABLED_KEY)? {
        match switch {
            Switch::Rule(rule) => drop(rules_off.insert(rule)),
            Switch::MagicNumbers => options.magic_number.enabled = false,
            Switch::MagicStrings => options.magic_string.enabled = false,
        }
    }
    // Only a rule can be opt-in, so a switch for a part of a rule adds nothing here.
    let rules_on = switches_of(request, ENABLED_KEY)?
        .into_iter()
        .filter_map(|switch| match switch {
            Switch::Rule(rule) => Some(rule),
            Switch::MagicNumbers | Switch::MagicStrings => None,
        })
        .collect();
    options.rules = RuleSelection::Standard {
        enabled: rules_on,
        disabled: rules_off,
    };
    Ok(options)
}

fn text_of<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} must be a string"))
}

/// Refuse a request that is not an object or holds a key no request has.
///
/// invariant: an unknown key is an error, as an unknown switch and an unknown configuration key
/// are. A host that spells `disabled` as `disable` is told, and is not answered with a report
/// under the defaults.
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

fn report_for(request_text: &str) -> Result<Value, String> {
    let request: Value = serde_json::from_str(request_text)
        .map_err(|error| format!("The request is not JSON: {error}"))?;
    check_shape(&request)?;
    let file_name = text_of(&request, FILE_NAME_KEY)?;
    let source = text_of(&request, SOURCE_KEY)?;
    let grammar =
        grammar_for(file_name).ok_or_else(|| format!("Unsupported file type: {file_name}"))?;
    let options = options_of(&request)?;
    let file = SourceFile {
        name: file_name,
        text: source,
    };
    let violations = analyze(file, grammar, &options)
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

/// What holds in a module built with any set of languages, and so in each of the nine shipped.
#[cfg(test)]
mod tests_in_any_build {
    use super::*;

    /// One file of each language, by the name that selects its grammar.
    const SAMPLES: [(&str, &str); 8] = [
        ("a.py", "x = 1\n"),
        ("A.fs", "module A\nlet x = 1\n"),
        ("a.ts", "const x = 1;\n"),
        ("A.kt", "val x = 1\n"),
        ("a.cpp", "int x = 1;\n"),
        ("A.cs", "class A { }\n"),
        ("a.erl", "-module(a).\n"),
        ("a.rs", "const X: i32 = 1;\n"),
    ];

    /// invariant: a language is either analyzed or refused by name; a module never answers for
    /// a language it was built without, and never panics on one.
    #[test]
    fn each_language_is_analyzed_when_built_in_and_refused_when_not() {
        let mut analyzed = 0;
        for (file_name, source) in SAMPLES {
            let response: Value = serde_json::from_str(&respond(
                &json!({ "fileName": file_name, "source": source }).to_string(),
            ))
            .unwrap();
            if handles(file_name) {
                assert_eq!(response["report"]["filesScanned"], 1, "{file_name}");
                analyzed += 1;
            } else {
                assert_eq!(
                    response,
                    json!({ "error": format!("Unsupported file type: {file_name}") })
                );
            }
        }
        // The module that only reads history holds no grammar, and refuses every language.
        let holds_a_language = cfg!(any(
            feature = "cpp",
            feature = "csharp",
            feature = "erlang",
            feature = "fsharp",
            feature = "kotlin",
            feature = "python",
            feature = "rust",
            feature = "typescript"
        ));
        assert!(
            analyzed > 0 || !holds_a_language,
            "the build holds a language and analyzed nothing"
        );
    }
}

/// The requests are Python, so these run in a build that holds Python.
#[cfg(all(test, feature = "python"))]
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
    fn a_check_that_is_off_by_default_runs_only_when_a_request_enables_it() {
        let source = "def find(key):\n    return key\n\n\na = find(x).strip()\nb = find(y).strip()\nc = find(z).strip()\n";
        let rules = |switches: Value| -> Vec<String> {
            let mut request = json!({ "fileName": "a.py", "source": source });
            for (key, names) in switches.as_object().into_iter().flatten() {
                request[key] = names.clone();
            }
            response(request)["report"]["files"][0]["violations"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|violation| violation["type"].as_str().map(str::to_owned))
                .collect()
        };
        assert_eq!(rules(json!({})), [] as [&str; 0]);
        assert_eq!(
            rules(json!({ "enabled": ["impedanceMismatch"] })),
            ["impedance-mismatch"]
        );
        assert_eq!(
            rules(json!({ "enabled": ["impedanceMismatch"], "disabled": ["impedanceMismatch"] })),
            [] as [&str; 0]
        );
        assert_eq!(
            response(json!({ "fileName": "a.py", "source": "", "enabled": ["impedance"] }))["error"],
            "enabled names an unknown check: \"impedance\""
        );
    }

    #[test]
    fn checks_are_switched_off_by_the_names_of_their_settings() {
        let source = "def f(c, a, b, d, e, g, h, i):\n    if c == \"abc\":\n        return 42\n    if a == \"abc\":\n        return 1\n    return 0\n";
        // The first two words of each finding's message.
        let with = |disabled: Value| -> Vec<String> {
            let answer =
                response(json!({ "fileName": "a.py", "source": source, "disabled": disabled }));
            answer["report"]["files"][0]["violations"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|violation| violation["message"].as_str())
                .map(|message| message.split(':').next().unwrap_or_default().to_owned())
                .collect()
        };
        assert_eq!(
            with(json!([])),
            ["Parameter explosion", "Magic string", "Magic number"]
        );
        assert_eq!(
            with(json!(["parameterCount"])),
            ["Magic string", "Magic number"]
        );
        assert_eq!(
            with(json!(["magicNumber"])),
            ["Parameter explosion", "Magic string"]
        );
        assert_eq!(
            with(json!(["magicString", "magicNumber", "parameterCount"])),
            [] as [&str; 0]
        );
        assert_eq!(
            response(json!({ "fileName": "a.py", "source": "", "disabled": ["magic"] }))["error"],
            "disabled names an unknown check: \"magic\""
        );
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
    fn a_request_with_an_unknown_key_or_of_another_shape_is_an_error() {
        let error = |request: Value| response(request)["error"].as_str().unwrap().to_owned();
        assert_eq!(
            error(json!({ "fileName": "a.py", "source": SOURCE, "disable": ["nesting"] })),
            "Unknown request key \"disable\" (expected one of: fileName, source, config, includeTestFiles, disabled, enabled)"
        );
        assert!(
            error(json!({ "fileName": "a.py", "source": SOURCE, "configuration": {} }))
                .starts_with("Unknown request key \"configuration\"")
        );
        assert_eq!(
            error(json!(["a.py", SOURCE])),
            "The request must be a JSON object"
        );
    }

    #[test]
    fn a_module_handles_only_the_languages_built_into_it() {
        assert!(handles("src/a.py"));
        assert!(!handles("notes.txt"));
    }
}
