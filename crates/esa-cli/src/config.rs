//! # Config
//!
//! Reading `.esaconfig.json`, the project file that sets detector thresholds for every host.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use esa_core::options::{Options, Thresholds};
use serde_json::Value;

/// The name of the project configuration file.
pub const FILE_NAME: &str = ".esaconfig.json";

const SCHEMA_KEY: &str = "$schema";

/// The nearest configuration file at or above `directory`, if any.
pub fn find(directory: &Path) -> Option<PathBuf> {
    directory
        .ancestors()
        .map(|ancestor| ancestor.join(FILE_NAME))
        .find(|candidate| candidate.is_file())
}

/// Read a configuration file and lay it over the built-in defaults.
///
/// invariant: a file that is found must be usable — a missing explicit file, unreadable text,
/// malformed JSON, an unknown key, or a wrongly typed value is an error, never a fall-back to
/// defaults, so a misspelled key cannot leave a default in force unnoticed.
pub fn load(path: &Path) -> Result<Options, String> {
    let shown = path.display();
    let text = fs::read_to_string(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("Configuration file not found: {shown}"),
        _ => format!("Could not read configuration {shown}: {error}"),
    })?;
    let invalid = |problem: String| format!("Invalid configuration {shown}: {problem}");
    let document: Value =
        serde_json::from_str(&text).map_err(|error| invalid(error.to_string()))?;
    options_from(&document).map_err(|problems| invalid(problems.join("; ")))
}

/// The type a configuration value must have.
#[derive(Clone, Copy)]
enum Kind {
    Integer,
    Number,
    Boolean,
    Text,
    NumberList,
    TextList,
}

/// One node of the configuration schema: a typed value, or a section with named entries.
enum Entry {
    Value(Kind),
    Section(&'static [(&'static str, Entry)]),
}

const THRESHOLD_PAIR: Entry = Entry::Section(&[
    ("mediumThreshold", Entry::Value(Kind::Integer)),
    ("highThreshold", Entry::Value(Kind::Integer)),
]);

const ERROR_SHADOWING_MODE: Entry = Entry::Section(&[
    ("threshold", Entry::Value(Kind::Number)),
    ("highThreshold", Entry::Value(Kind::Number)),
    ("minItems", Entry::Value(Kind::Integer)),
]);

/// Every key the reference reads from the file, with its type.
///
/// invariant: the same keys, types, and entry order as `rootSchema` in `src/Core/ConfigSchema.fs`;
/// the order is the order "expected one of" messages list them in.
const ROOT: Entry = Entry::Section(&[
    (SCHEMA_KEY, Entry::Value(Kind::Text)),
    (NESTING_KEY, THRESHOLD_PAIR),
    (CYCLOMATIC_KEY, THRESHOLD_PAIR),
    (COGNITIVE_KEY, THRESHOLD_PAIR),
    (PARAMETER_COUNT_KEY, THRESHOLD_PAIR),
    (
        "coherence",
        Entry::Section(&[
            ("largeFunctionLines", Entry::Value(Kind::Integer)),
            ("maxLargeFunctions", Entry::Value(Kind::Integer)),
            ("singleDomainNameShare", Entry::Value(Kind::Number)),
            ("maxTypeDiversityRatio", Entry::Value(Kind::Number)),
            ("minTypedCoverage", Entry::Value(Kind::Number)),
            ("siblingOpenThreshold", Entry::Value(Kind::Integer)),
            ("importBreadthThreshold", Entry::Value(Kind::Integer)),
            ("highImportBreadthThreshold", Entry::Value(Kind::Integer)),
            ("countTypeOnlyImports", Entry::Value(Kind::Boolean)),
            ("memberImportFanOutThreshold", Entry::Value(Kind::Integer)),
            ("utilsFileFunctionCount", Entry::Value(Kind::Integer)),
            ("genericFunctionCount", Entry::Value(Kind::Integer)),
            ("highFunctionCount", Entry::Value(Kind::Integer)),
            ("godClassMethodCountMedium", Entry::Value(Kind::Integer)),
            ("godClassMethodCountHigh", Entry::Value(Kind::Integer)),
            (
                "largeFunctionSeverityMultiplier",
                Entry::Value(Kind::Number),
            ),
        ]),
    ),
    (
        "matchOpportunity",
        Entry::Section(&[("minBranches", Entry::Value(Kind::Integer))]),
    ),
    (
        "errorShadowing",
        Entry::Section(&[
            ("protectedScope", ERROR_SHADOWING_MODE),
            ("recovery", ERROR_SHADOWING_MODE),
            (
                "recoveryBlock",
                Entry::Section(&[("maxLines", Entry::Value(Kind::Integer))]),
            ),
        ]),
    ),
    (
        "magicNumber",
        Entry::Section(&[("allowlist", Entry::Value(Kind::NumberList))]),
    ),
    (
        "magicString",
        Entry::Section(&[
            ("minDuplicates", Entry::Value(Kind::Integer)),
            ("allowlist", Entry::Value(Kind::TextList)),
        ]),
    ),
]);

const NESTING_KEY: &str = "nesting";
const CYCLOMATIC_KEY: &str = "cyclomaticComplexity";
const COGNITIVE_KEY: &str = "cognitiveComplexity";
/// The top-level keys whose settings the native analyzer reads.
const PARAMETER_COUNT_KEY: &str = "parameterCount";
const PORTED_KEYS: [&str; 5] = [
    SCHEMA_KEY,
    NESTING_KEY,
    CYCLOMATIC_KEY,
    COGNITIVE_KEY,
    PARAMETER_COUNT_KEY,
];

impl Kind {
    fn description(self) -> &'static str {
        match self {
            Self::Integer => "an integer",
            Self::Number => "a number",
            Self::Boolean => "true or false",
            Self::Text => "a string",
            Self::NumberList => "an array of numbers",
            Self::TextList => "an array of strings",
        }
    }

    fn accepts(self, value: &Value) -> bool {
        let every = |value: &Value, accepts: fn(&Value) -> bool| {
            value
                .as_array()
                .is_some_and(|items| items.iter().all(accepts))
        };
        match self {
            Self::Integer => integer(value).is_some(),
            Self::Number => value.is_number(),
            Self::Boolean => value.is_boolean(),
            Self::Text => value.is_string(),
            Self::NumberList => every(value, Value::is_number),
            Self::TextList => every(value, Value::is_string),
        }
    }
}

/// The integer a JSON number denotes. `2.0` is the integer 2, as it is to the reference.
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0)
            .map(|number| number as i64)
    })
}

/// Every way `value` departs from the schema `entry`, each named by its dotted path.
fn problems_at(path: &str, entry: &Entry, value: &Value) -> Vec<String> {
    match (entry, value) {
        (Entry::Value(kind), value) if kind.accepts(value) => Vec::new(),
        (Entry::Value(kind), _) => vec![format!("\"{path}\" must be {}", kind.description())],
        (Entry::Section(entries), Value::Object(members)) => members
            .iter()
            .flat_map(|(key, child)| {
                let key_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (entries.iter().find(|(name, _)| name == key), child) {
                    (None, _) => {
                        let allowed: Vec<&str> = entries.iter().map(|(name, _)| *name).collect();
                        vec![format!(
                            "unknown key \"{key_path}\" (expected one of: {})",
                            allowed.join(", ")
                        )]
                    }
                    (Some(_), Value::Null) => Vec::new(),
                    (Some((_, child_entry)), child) => problems_at(&key_path, child_entry, child),
                }
            })
            .collect(),
        (Entry::Section(_), _) => vec![format!("\"{path}\" must be an object")],
    }
}

/// The options a parsed configuration document describes, or every problem found in it.
///
/// decision: the document is checked against the reference's whole schema, so an invalid file gets
/// the reference's messages. A valid section for a detector that is not ported yet is then refused
/// by name instead of being accepted and ignored.
fn options_from(document: &Value) -> Result<Options, Vec<String>> {
    let Some(sections) = document.as_object() else {
        return Err(vec!["Expected a JSON object".to_owned()]);
    };
    let problems = problems_at("", &ROOT, document);
    if !problems.is_empty() {
        return Err(problems);
    }
    let not_ported: Vec<String> = sections
        .iter()
        .filter(|(key, value)| !PORTED_KEYS.contains(&key.as_str()) && !value.is_null())
        .map(|(key, _)| format!("\"{key}\" is not supported by the native analyzer yet"))
        .collect();
    if !not_ported.is_empty() {
        return Err(not_ported);
    }

    let thresholds = |section: &str, defaults: Thresholds| {
        let boundary = |key: &str| {
            sections
                .get(section)
                .and_then(|section| section.get(key))
                .and_then(integer)
        };
        Thresholds {
            medium: boundary("mediumThreshold").unwrap_or(defaults.medium),
            high: boundary("highThreshold").unwrap_or(defaults.high),
        }
    };
    let defaults = Options::default();
    Ok(Options {
        nesting: thresholds(NESTING_KEY, defaults.nesting),
        cyclomatic: thresholds(CYCLOMATIC_KEY, defaults.cyclomatic),
        cognitive: thresholds(COGNITIVE_KEY, defaults.cognitive),
        parameter_count: thresholds(PARAMETER_COUNT_KEY, defaults.parameter_count),
        ..defaults
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_support::scratch_directory;

    #[test]
    fn an_empty_document_keeps_the_defaults() {
        assert_eq!(options_from(&json!({})), Ok(Options::default()));
        assert_eq!(
            options_from(&json!({ "$schema": "x", "nesting": null })),
            Ok(Options::default())
        );
    }

    #[test]
    fn each_ported_measure_reads_its_own_section() {
        let options = options_from(&json!({
            "cyclomaticComplexity": { "mediumThreshold": 4 },
            "cognitiveComplexity": { "highThreshold": 30 },
        }))
        .unwrap();

        assert_eq!(
            options.cyclomatic,
            Thresholds {
                medium: 4,
                high: 15
            }
        );
        assert_eq!(
            options.cognitive,
            Thresholds {
                medium: 15,
                high: 30
            }
        );
        assert_eq!(options.nesting, Options::default().nesting);
    }

    #[test]
    fn nesting_thresholds_override_only_what_they_set() {
        let options =
            options_from(&json!({ "nesting": { "highThreshold": 9, "mediumThreshold": null } }))
                .unwrap();
        assert_eq!((options.nesting.medium, options.nesting.high), (3, 9));
    }

    #[test]
    fn every_schema_problem_is_reported_at_once_by_dotted_path() {
        let problems = options_from(&json!({
            "nesting": { "mediumThreshold": "3", "highThreshold": 2.5, "depth": 1 },
            "nestng": {},
            "magicNumber": { "allowlist": [7, "x"] },
            "errorShadowing": { "recovery": 4 }
        }))
        .unwrap_err();

        assert_eq!(
            problems,
            [
                "\"nesting.mediumThreshold\" must be an integer",
                "\"nesting.highThreshold\" must be an integer",
                "unknown key \"nesting.depth\" (expected one of: mediumThreshold, highThreshold)",
                "unknown key \"nestng\" (expected one of: $schema, nesting, cyclomaticComplexity, cognitiveComplexity, parameterCount, coherence, matchOpportunity, errorShadowing, magicNumber, magicString)",
                "\"magicNumber.allowlist\" must be an array of numbers",
                "\"errorShadowing.recovery\" must be an object",
            ]
        );
        assert_eq!(
            options_from(&json!([])).unwrap_err(),
            ["Expected a JSON object"]
        );
    }

    #[test]
    fn a_whole_number_written_with_a_fraction_is_an_integer() {
        let options = options_from(&json!({ "nesting": { "mediumThreshold": 2.0 } })).unwrap();
        assert_eq!(options.nesting.medium, 2);
    }

    #[test]
    fn a_valid_section_for_an_unported_detector_is_refused_by_name() {
        let problems =
            options_from(&json!({ "magicNumber": { "allowlist": [7] }, "coherence": null }))
                .unwrap_err();
        assert_eq!(
            problems,
            ["\"magicNumber\" is not supported by the native analyzer yet"]
        );
    }

    #[test]
    fn a_missing_file_and_malformed_text_are_distinct_errors() {
        let directory = scratch_directory("config-load");
        fs::create_dir_all(&directory).unwrap();
        let broken = directory.join("broken.json");
        fs::write(&broken, "{ nope").unwrap();

        assert!(
            load(&directory.join("absent.json"))
                .unwrap_err()
                .starts_with("Configuration file not found: ")
        );
        assert!(
            load(&broken)
                .unwrap_err()
                .starts_with("Invalid configuration ")
        );
    }

    #[test]
    fn the_nearest_file_at_or_above_a_directory_is_found() {
        let directory = scratch_directory("config-find");
        let nested = directory.join("a/b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(directory.join("a").join(FILE_NAME), "{}").unwrap();

        assert_eq!(find(&nested), Some(directory.join("a").join(FILE_NAME)));
    }
}
