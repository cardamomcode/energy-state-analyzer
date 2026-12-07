//! # Config
//!
//! What a `.esaconfig.json` document may hold, and the options it gives when laid over the
//! built-in defaults. Hosts find and read the file; this module only reads the parsed document.

use serde_json::Value;

use crate::options::{
    BranchThresholds, CoherenceOptions, ErrorShadowingOptions, MagicStringOptions, Options,
    ShareThresholds, Thresholds,
};

const SCHEMA_KEY: &str = "$schema";
/// The key under which a configuration names the file it builds on. A host reads that file and
/// lays this one over it with `layered`; `options_from` accepts the key and does not read it.
pub const EXTENDS_KEY: &str = "extends";

/// The type a configuration value must have.
#[derive(Debug, Clone, Copy)]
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

const THRESHOLD_TRIPLE: Entry = Entry::Section(&[
    ("lowThreshold", Entry::Value(Kind::Integer)),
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
    (EXTENDS_KEY, Entry::Value(Kind::Text)),
    (NESTING_KEY, THRESHOLD_PAIR),
    (CYCLOMATIC_KEY, THRESHOLD_PAIR),
    (COGNITIVE_KEY, THRESHOLD_PAIR),
    (PARAMETER_COUNT_KEY, THRESHOLD_PAIR),
    (
        COHERENCE_KEY,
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
        MATCH_OPPORTUNITY_KEY,
        Entry::Section(&[("minBranches", Entry::Value(Kind::Integer))]),
    ),
    (OVERSIZED_BRANCH_KEY, THRESHOLD_TRIPLE),
    (
        ERROR_SHADOWING_KEY,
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
        MAGIC_NUMBER_KEY,
        Entry::Section(&[("allowlist", Entry::Value(Kind::NumberList))]),
    ),
    (
        MAGIC_STRING_KEY,
        Entry::Section(&[
            ("minDuplicates", Entry::Value(Kind::Integer)),
            ("allowlist", Entry::Value(Kind::TextList)),
        ]),
    ),
]);

const NESTING_KEY: &str = "nesting";
const CYCLOMATIC_KEY: &str = "cyclomaticComplexity";
const COGNITIVE_KEY: &str = "cognitiveComplexity";
const PARAMETER_COUNT_KEY: &str = "parameterCount";
const MAGIC_NUMBER_KEY: &str = "magicNumber";
const MAGIC_STRING_KEY: &str = "magicString";
const MATCH_OPPORTUNITY_KEY: &str = "matchOpportunity";
const OVERSIZED_BRANCH_KEY: &str = "oversizedBranch";
const ERROR_SHADOWING_KEY: &str = "errorShadowing";
const COHERENCE_KEY: &str = "coherence";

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

/// The document that results from laying `upper` over `lower`: a configuration over the one it
/// extends.
///
/// invariant: sections are combined key by key. A list is the lower list followed by the upper
/// entries it lacks, so an extending file adds to an allowlist and cannot shorten it, as a
/// project's allowlist adds to the built-in one. Any other value in `upper` replaces the one in
/// `lower`, and a `null` in `upper` leaves the lower value in force.
pub fn layered(lower: &Value, upper: &Value) -> Value {
    match (lower, upper) {
        (lower, Value::Null) => lower.clone(),
        (Value::Object(lower), Value::Object(upper)) => {
            let mut combined = lower.clone();
            for (key, value) in upper {
                let value = match lower.get(key) {
                    Some(beneath) => layered(beneath, value),
                    None => value.clone(),
                };
                combined.insert(key.clone(), value);
            }
            Value::Object(combined)
        }
        (Value::Array(lower), Value::Array(upper)) => {
            let added = upper.iter().filter(|item| !lower.contains(item));
            Value::Array(lower.iter().chain(added).cloned().collect())
        }
        (_, upper) => upper.clone(),
    }
}

/// The options a parsed configuration document describes, or every problem found in it.
///
/// decision: the document is checked against the reference's whole schema before any value is
/// read, so an invalid file gets the reference's messages.
pub fn options_from(document: &Value) -> Result<Options, Vec<String>> {
    let Some(sections) = document.as_object() else {
        return Err(vec!["Expected a JSON object".to_owned()]);
    };
    let problems = problems_at("", &ROOT, document);
    if !problems.is_empty() {
        return Err(problems);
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
    let allowed_numbers = sections
        .get(MAGIC_NUMBER_KEY)
        .and_then(|section| section.get("allowlist"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64);
    let magic_string = |key: &str| {
        sections
            .get(MAGIC_STRING_KEY)
            .and_then(|section| section.get(key))
    };
    let allowed_strings = magic_string("allowlist")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(str::to_owned));
    let defaults = Options::default();
    Ok(Options {
        coherence: coherence(sections.get(COHERENCE_KEY), defaults.coherence),
        error_shadowing: error_shadowing(
            sections.get(ERROR_SHADOWING_KEY),
            defaults.error_shadowing,
        ),
        nesting: thresholds(NESTING_KEY, defaults.nesting),
        cyclomatic: thresholds(CYCLOMATIC_KEY, defaults.cyclomatic),
        cognitive: thresholds(COGNITIVE_KEY, defaults.cognitive),
        parameter_count: thresholds(PARAMETER_COUNT_KEY, defaults.parameter_count),
        magic_number: defaults.magic_number.clone().allowing(allowed_numbers),
        match_min_branches: sections
            .get(MATCH_OPPORTUNITY_KEY)
            .and_then(|section| section.get("minBranches"))
            .and_then(integer)
            .unwrap_or(defaults.match_min_branches),
        oversized_branch: oversized_branch(
            sections.get(OVERSIZED_BRANCH_KEY),
            defaults.oversized_branch,
        ),
        magic_string: MagicStringOptions {
            min_duplicates: magic_string("minDuplicates")
                .and_then(integer)
                .unwrap_or(defaults.magic_string.min_duplicates),
            ..defaults.magic_string.clone().allowing(allowed_strings)
        },
        ..defaults
    })
}

/// The thresholds of the `oversizedBranch` section laid over the defaults.
fn oversized_branch(section: Option<&Value>, defaults: BranchThresholds) -> BranchThresholds {
    let boundary = |key: &str, default: i64| {
        section
            .and_then(|section| section.get(key))
            .and_then(integer)
            .unwrap_or(default)
    };
    BranchThresholds {
        low: boundary("lowThreshold", defaults.low),
        medium: boundary("mediumThreshold", defaults.medium),
        high: boundary("highThreshold", defaults.high),
    }
}

/// The coherence thresholds of the `coherence` section laid over the defaults.
fn coherence(section: Option<&Value>, defaults: CoherenceOptions) -> CoherenceOptions {
    let setting = |key: &str| section.and_then(|section| section.get(key));
    let whole = |key: &str, default: i64| setting(key).and_then(integer).unwrap_or(default);
    let fraction =
        |key: &str, default: f64| setting(key).and_then(Value::as_f64).unwrap_or(default);
    CoherenceOptions {
        large_function_lines: whole("largeFunctionLines", defaults.large_function_lines),
        max_large_functions: whole("maxLargeFunctions", defaults.max_large_functions),
        single_domain_name_share: fraction(
            "singleDomainNameShare",
            defaults.single_domain_name_share,
        ),
        max_type_diversity_ratio: fraction(
            "maxTypeDiversityRatio",
            defaults.max_type_diversity_ratio,
        ),
        min_typed_coverage: fraction("minTypedCoverage", defaults.min_typed_coverage),
        sibling_open_threshold: whole("siblingOpenThreshold", defaults.sibling_open_threshold),
        import_breadth_threshold: whole(
            "importBreadthThreshold",
            defaults.import_breadth_threshold,
        ),
        high_import_breadth_threshold: whole(
            "highImportBreadthThreshold",
            defaults.high_import_breadth_threshold,
        ),
        count_type_only_imports: setting("countTypeOnlyImports")
            .and_then(Value::as_bool)
            .unwrap_or(defaults.count_type_only_imports),
        member_import_fan_out_threshold: whole(
            "memberImportFanOutThreshold",
            defaults.member_import_fan_out_threshold,
        ),
        utils_file_function_count: whole(
            "utilsFileFunctionCount",
            defaults.utils_file_function_count,
        ),
        generic_function_count: whole("genericFunctionCount", defaults.generic_function_count),
        high_function_count: whole("highFunctionCount", defaults.high_function_count),
        god_class_method_count_medium: whole(
            "godClassMethodCountMedium",
            defaults.god_class_method_count_medium,
        ),
        god_class_method_count_high: whole(
            "godClassMethodCountHigh",
            defaults.god_class_method_count_high,
        ),
        large_function_severity_multiplier: fraction(
            "largeFunctionSeverityMultiplier",
            defaults.large_function_severity_multiplier,
        ),
    }
}

/// The error-boundary thresholds of the `errorShadowing` section laid over the defaults.
fn error_shadowing(
    section: Option<&Value>,
    defaults: ErrorShadowingOptions,
) -> ErrorShadowingOptions {
    let setting = |part: &str, key: &str| {
        section
            .and_then(|section| section.get(part))
            .and_then(|part| part.get(key))
    };
    let share = |part: &str, defaults: ShareThresholds| ShareThresholds {
        threshold: setting(part, "threshold")
            .and_then(Value::as_f64)
            .unwrap_or(defaults.threshold),
        high_threshold: setting(part, "highThreshold")
            .and_then(Value::as_f64)
            .unwrap_or(defaults.high_threshold),
        min_items: setting(part, "minItems")
            .and_then(integer)
            .unwrap_or(defaults.min_items),
    };
    ErrorShadowingOptions {
        protected_scope: share("protectedScope", defaults.protected_scope),
        recovery: share("recovery", defaults.recovery),
        recovery_block_max_lines: setting("recoveryBlock", "maxLines")
            .and_then(integer)
            .unwrap_or(defaults.recovery_block_max_lines),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The dotted path and type of every value the schema holds beneath `entry`.
    fn leaves(path: &str, entry: &Entry) -> Vec<(String, Kind)> {
        match entry {
            Entry::Value(kind) => vec![(path.to_owned(), *kind)],
            Entry::Section(entries) => entries
                .iter()
                .flat_map(|(name, child)| {
                    let below = match path {
                        "" => (*name).to_owned(),
                        path => format!("{path}.{name}"),
                    };
                    leaves(&below, child)
                })
                .collect(),
        }
    }

    /// A document that sets the one value at `path`.
    fn document_setting(path: &str, value: Value) -> Value {
        path.rsplit('.')
            .fold(value, |inner, key| json!({ key: inner }))
    }

    /// Values of a type that no default is equal to.
    fn unusual_values(kind: Kind) -> Vec<Value> {
        match kind {
            Kind::Integer => vec![json!(977)],
            Kind::Number => vec![json!(0.123)],
            Kind::Boolean => vec![json!(true), json!(false)],
            Kind::Text => vec![json!("unusual")],
            Kind::NumberList => vec![json!([977123])],
            Kind::TextList => vec![json!(["an unusual string"])],
        }
    }

    /// invariant: a key the schema accepts is a key the readers read. A key added to `ROOT` and
    /// to no reader would be accepted in a project's file and change nothing, without a word.
    #[test]
    fn the_oversized_branch_section_sets_its_three_thresholds_over_the_defaults() {
        let options =
            options_from(&json!({"oversizedBranch": {"lowThreshold": 4, "highThreshold": 40}}))
                .unwrap();

        assert_eq!(
            options.oversized_branch,
            BranchThresholds {
                low: 4,
                medium: 15,
                high: 40
            }
        );
    }

    #[test]
    fn every_value_the_schema_accepts_changes_the_options() {
        let unread: Vec<String> = leaves("", &ROOT)
            .into_iter()
            .filter(|(path, _)| ![SCHEMA_KEY, EXTENDS_KEY].contains(&path.as_str()))
            .filter(|(path, kind)| {
                unusual_values(*kind).into_iter().all(|value| {
                    options_from(&document_setting(path, value)) == Ok(Options::default())
                })
            })
            .map(|(path, _)| path)
            .collect();
        assert_eq!(unread, Vec::<String>::new());
    }

    /// The schema as a list of `name kind` lines, sections spelled as the F# source spells them.
    fn spelled(entries: &[(&str, Entry)], lines: &mut Vec<String>) {
        for (name, entry) in entries {
            let children = match entry {
                Entry::Value(kind) => {
                    lines.push(format!("{name} Value {kind:?}"));
                    continue;
                }
                Entry::Section(children) => children,
            };
            let names: Vec<&str> = children.iter().map(|(name, _)| *name).collect();
            match names[..] {
                ["mediumThreshold", "highThreshold"] => lines.push(format!("{name} thresholdPair")),
                ["threshold", "highThreshold", "minItems"] => {
                    lines.push(format!("{name} errorShadowingMode"));
                }
                _ => {
                    lines.push(format!("{name} Section"));
                    spelled(children, lines);
                }
            }
        }
    }

    /// Every `"name", kind` pair of F# source text, in order.
    fn pairs_in(source: &str) -> Vec<String> {
        let mut pieces = source.split('"');
        let mut lines = Vec::new();
        while let (Some(_), Some(name), Some(after)) =
            (pieces.next(), pieces.next(), pieces.clone().next())
        {
            let mut words = after.trim_start_matches(',').split_whitespace();
            let kind = match words.next() {
                Some("Value") => format!("Value {}", words.next().unwrap_or_default()),
                Some(word) => word.to_owned(),
                None => String::new(),
            };
            lines.push(format!("{name} {}", kind.trim_end_matches(';')));
        }
        lines
    }

    /// Guards the two schemas against drifting apart: the extension validates a project's file
    /// with the F# one before the analysis core reads it with this one.
    #[test]
    fn the_schema_equals_the_reference_schema() {
        use std::fs;
        use std::path::Path;

        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/Core/ConfigSchema.fs");
        let source = fs::read_to_string(file).unwrap();
        let (_, schemas) = source.split_once("let private thresholdPair =").unwrap();
        let (schemas, _) = schemas.split_once("/// Name a value shape").unwrap();

        let (Entry::Section(pair), Entry::Section(mode), Entry::Section(root)) =
            (THRESHOLD_PAIR, ERROR_SHADOWING_MODE, ROOT)
        else {
            panic!("the three schemas are sections");
        };
        let mut expected = Vec::new();
        spelled(pair, &mut expected);
        spelled(mode, &mut expected);
        spelled(root, &mut expected);
        assert_eq!(pairs_in(schemas), expected);
    }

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
                "unknown key \"nestng\" (expected one of: $schema, extends, nesting, cyclomaticComplexity, cognitiveComplexity, parameterCount, coherence, matchOpportunity, oversizedBranch, errorShadowing, magicNumber, magicString)",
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
    fn coherence_settings_replace_only_the_values_given() {
        let options = options_from(&json!({ "coherence": {
            "largeFunctionLines": 7, "minTypedCoverage": 1, "countTypeOnlyImports": false, "godClassMethodCountHigh": 30.0
        } }))
        .unwrap();
        let expected = CoherenceOptions {
            large_function_lines: 7,
            min_typed_coverage: 1.0,
            count_type_only_imports: false,
            god_class_method_count_high: 30,
            ..CoherenceOptions::default()
        };

        assert_eq!(options.coherence, expected);
    }

    #[test]
    fn magic_string_settings_add_to_the_structural_strings_and_set_the_threshold() {
        let options = options_from(
            &json!({ "magicString": { "minDuplicates": 3, "allowlist": ["id", "utf-8"] } }),
        )
        .unwrap();

        assert_eq!(options.magic_string.min_duplicates, 3);
        assert_eq!(
            options.magic_string.allowlist,
            ["", "utf-8", "__main__", "id"]
        );
    }

    #[test]
    fn a_magic_number_allowlist_adds_to_the_structural_values() {
        let options =
            options_from(&json!({ "magicNumber": { "allowlist": [60, 1, 2.5] } })).unwrap();
        assert_eq!(
            options.magic_number.allowlist,
            [0.0, 1.0, -1.0, 2.0, 60.0, 2.5]
        );
    }

    #[test]
    fn error_shadowing_settings_replace_only_the_values_given() {
        let options = options_from(&json!({ "errorShadowing": {
            "protectedScope": { "threshold": 0.25, "minItems": 3 },
            "recovery": { "highThreshold": 1 },
            "recoveryBlock": { "maxLines": 7 }
        } }))
        .unwrap();
        let boundary = options.error_shadowing;

        assert_eq!(
            boundary.protected_scope,
            ShareThresholds {
                threshold: 0.25,
                high_threshold: 0.7,
                min_items: 3
            }
        );
        assert_eq!(
            boundary.recovery,
            ShareThresholds {
                threshold: 0.5,
                high_threshold: 1.0,
                min_items: 5
            }
        );
        assert_eq!(boundary.recovery_block_max_lines, 7);
    }

    #[test]
    fn an_extending_document_is_laid_over_its_base_key_by_key() {
        let base = json!({
            "nesting": { "mediumThreshold": 2, "highThreshold": 6 },
            "cyclomaticComplexity": { "highThreshold": 30 },
            "magicNumber": { "allowlist": [1024, 3600] },
        });
        let extending = json!({
            "extends": "../.esaconfig.json",
            "nesting": { "highThreshold": 4, "mediumThreshold": null },
            "magicNumber": { "allowlist": [3600, 42] },
        });

        assert_eq!(
            layered(&base, &extending),
            json!({
                "extends": "../.esaconfig.json",
                "nesting": { "mediumThreshold": 2, "highThreshold": 4 },
                "cyclomaticComplexity": { "highThreshold": 30 },
                "magicNumber": { "allowlist": [1024, 3600, 42] },
            })
        );
    }

    #[test]
    fn the_extends_key_is_accepted_as_text_and_not_read() {
        let options = options_from(&json!({ "extends": "../base.json" })).unwrap();
        assert_eq!(options.nesting, Options::default().nesting);
        assert_eq!(
            options_from(&json!({ "extends": 3 })).unwrap_err(),
            ["\"extends\" must be a string"]
        );
    }
}
