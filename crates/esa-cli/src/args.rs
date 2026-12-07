//! # Args
//!
//! Command-line parsing. Pure: tokens in, a request or a message out. The accepted command line is
//! the one `docs/cli.md` describes.

use std::collections::BTreeMap;

use esa_core::options::{RuleSelection, parse_rule_names};
use esa_core::violation::Severity;

use crate::threshold_flags::ThresholdFlags;

/// A parsed request to scan or to compare. Absent thresholds keep their absence so configuration
/// can supply them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub paths: Vec<String>,
    pub config_file: Option<String>,
    pub rules: RuleSelection,
    pub nesting: ThresholdFlags,
    pub cyclomatic: ThresholdFlags,
    pub cognitive: ThresholdFlags,
    pub parameter_count: ThresholdFlags,
    /// Whether the literal rules also look at test files.
    pub include_test_files: bool,
    pub mode: Mode,
}

/// What a run does with the files it analyzes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Report the findings of the named paths, and fail on a finding at or above `fail_on`.
    Scan { fail_on: Severity, report: Report },
    /// Compare the scores of changed files with their scores at `base_ref`, and fail on a file
    /// that got worse.
    Diff {
        base_ref: String,
        format: DiffFormat,
    },
}

/// The format a comparison is printed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffFormat {
    /// The table for a pull-request comment; the default.
    Markdown,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Version,
    /// Boxed, because a request is far larger than the other invocations.
    Run(Box<Request>),
}

/// Flags that take the following token as their value.
const VALUE_FLAGS: [&str; 14] = [
    "base-ref",
    "report",
    "config",
    "fail-on",
    "only",
    "disable",
    "medium-nesting",
    "high-nesting",
    "medium-cyclomatic",
    "high-cyclomatic",
    "medium-cognitive",
    "high-cognitive",
    "medium-parameter-count",
    "high-parameter-count",
];

/// Value flags whose value must be an integer, in the order an invalid one is reported.
const INTEGER_FLAGS: [&str; 8] = [
    "high-cognitive",
    "high-cyclomatic",
    "high-nesting",
    "high-parameter-count",
    "medium-cognitive",
    "medium-cyclomatic",
    "medium-nesting",
    "medium-parameter-count",
];

const BOOLEAN_FLAG: &str = "include-test-files";
/// Flags whose value is a list of rule names.
const LIST_FLAGS: [&str; 2] = ["only", "disable"];
/// What separates the names of a list.
const LIST_SEPARATOR: &str = ",";
const FLAG_PREFIX: &str = "--";
const DEFAULT_FAIL_ON: Severity = Severity::Medium;

type Flags = BTreeMap<String, String>;

/// Parse the arguments that follow the program name.
///
/// invariant: `--help`, `-h`, and `--version` are answered before any validation, so they work
/// beside arguments that would otherwise be rejected.
pub fn parse(arguments: &[String]) -> Result<Invocation, String> {
    if arguments
        .iter()
        .any(|argument| matches!(argument.as_str(), "--help" | "-h"))
    {
        return Ok(Invocation::Help);
    }
    if arguments.iter().any(|argument| argument == "--version") {
        return Ok(Invocation::Version);
    }

    let (paths, flags) = split(arguments)?;
    if let Some(name) = INTEGER_FLAGS.iter().find(|name| {
        flags
            .get(**name)
            .is_some_and(|value| integer(value).is_none())
    }) {
        return Err(format!("Invalid integer for --{name}"));
    }
    let report = flags
        .get("report")
        .map(|name| Report::from_name(name))
        .transpose()?;
    let fail_on = fail_on(&flags)?;
    let rules = rules(&flags)?;

    // decision: a comparison has two formats. It is printed as the Markdown table unless a
    // format is named; `human` asks for something to read and gets the table too. `json` gives
    // JSON, and so does `sarif`, which has no form for a comparison. A scan is printed as JSON
    // unless a format is named.
    let mode = match flags.get("base-ref") {
        Some(base_ref) => Mode::Diff {
            base_ref: base_ref.clone(),
            format: match report {
                None | Some(Report::Markdown | Report::Human) => DiffFormat::Markdown,
                Some(Report::Json | Report::Sarif) => DiffFormat::Json,
            },
        },
        None => Mode::Scan {
            fail_on: fail_on.unwrap_or(DEFAULT_FAIL_ON),
            report: report.unwrap_or(Report::Json),
        },
    };

    let flag = |name: String| flags.get(&name).and_then(|value| integer(value));
    let thresholds = |measure: &str| ThresholdFlags {
        medium: flag(format!("medium-{measure}")),
        high: flag(format!("high-{measure}")),
    };
    Ok(Invocation::Run(Box::new(Request {
        paths,
        config_file: flags.get("config").cloned(),
        rules,
        nesting: thresholds("nesting"),
        cyclomatic: thresholds("cyclomatic"),
        cognitive: thresholds("cognitive"),
        parameter_count: thresholds("parameter-count"),
        include_test_files: flags.contains_key(BOOLEAN_FLAG),
        mode,
    })))
}

/// The format a scan is printed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// The structured report for scripts and agents; the default.
    Json,
    /// The compact table of scores per file.
    Markdown,
    /// The longer prioritized report for a reader.
    Human,
    /// The code-scanning interchange format.
    Sarif,
}

impl Report {
    fn from_name(name: &str) -> Result<Self, String> {
        match name {
            "json" => Ok(Self::Json),
            "md" | "markdown" => Ok(Self::Markdown),
            "human" => Ok(Self::Human),
            "sarif" => Ok(Self::Sarif),
            other => Err(format!("Unsupported report format: {other}")),
        }
    }
}

/// Separate positional paths from flags.
///
/// invariant: a repeated flag keeps its last value, except a list of rules (`--only`,
/// `--disable`), whose repeats add up. `--disable nesting --disable magic` switches both off;
/// keeping the last would switch `nesting` back on without a word.
fn split(arguments: &[String]) -> Result<(Vec<String>, Flags), String> {
    let (mut paths, mut flags) = (Vec::new(), Flags::new());
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match argument.strip_prefix(FLAG_PREFIX) {
            None => paths.push(argument.clone()),
            Some(BOOLEAN_FLAG) => drop(flags.insert(BOOLEAN_FLAG.to_owned(), "true".to_owned())),
            Some(name) if VALUE_FLAGS.contains(&name) => {
                let value = remaining
                    .clone()
                    .next()
                    .filter(|value| !value.starts_with(FLAG_PREFIX));
                let value = value.ok_or_else(|| format!("Missing value for --{name}"))?;
                remaining.next();
                let value = match flags.get(name) {
                    Some(earlier) if LIST_FLAGS.contains(&name) => {
                        format!("{earlier}{LIST_SEPARATOR}{value}")
                    }
                    _ => value.clone(),
                };
                flags.insert(name.to_owned(), value);
            }
            Some(_) => return Err(format!("Unknown option: {argument}")),
        }
    }
    Ok((paths, flags))
}

/// A 32-bit integer, the range the reference accepts for a threshold.
fn integer(value: &str) -> Option<i64> {
    value.trim().parse::<i32>().ok().map(i64::from)
}

fn fail_on(flags: &Flags) -> Result<Option<Severity>, String> {
    match (flags.get("fail-on"), flags.contains_key("base-ref")) {
        (Some(_), true) => Err(
            "--fail-on applies to scan mode; with --base-ref the run fails on a worsened file"
                .to_owned(),
        ),
        (Some(value), false) => Severity::from_name(value).map(Some).ok_or_else(|| {
            format!("Unsupported --fail-on level: {value} (expected low, medium, or high)")
        }),
        (None, _) => Ok(None),
    }
}

fn rules(flags: &Flags) -> Result<RuleSelection, String> {
    match (flags.get("only"), flags.get("disable")) {
        (Some(_), Some(_)) => Err("--only and --disable cannot be combined".to_owned()),
        (Some(names), None) => parse_rule_names(names)
            .map(RuleSelection::Only)
            .map_err(|problem| format!("--only: {problem}")),
        (None, Some(names)) => parse_rule_names(names)
            .map(RuleSelection::AllExcept)
            .map_err(|problem| format!("--disable: {problem}")),
        (None, None) => Ok(RuleSelection::All),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use esa_core::violation::Rule;

    use super::*;

    fn parse_words(line: &str) -> Result<Invocation, String> {
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&words)
    }

    fn request(line: &str) -> Request {
        match parse_words(line) {
            Ok(Invocation::Run(request)) => *request,
            other => panic!("expected a request, got {other:?}"),
        }
    }

    #[test]
    fn paths_and_flags_may_be_mixed_and_a_repeated_flag_keeps_its_last_value() {
        let parsed = request(
            "a.py --medium-nesting 1 src --medium-nesting 2 --high-nesting -4 --config c.json --high-cyclomatic 7 --medium-cognitive 0 --high-parameter-count 6",
        );

        assert_eq!(parsed.paths, ["a.py", "src"]);
        assert_eq!(
            (parsed.nesting.medium, parsed.nesting.high),
            (Some(2), Some(-4))
        );
        assert_eq!(
            parsed.cyclomatic,
            ThresholdFlags {
                medium: None,
                high: Some(7)
            }
        );
        assert_eq!(
            parsed.cognitive,
            ThresholdFlags {
                medium: Some(0),
                high: None
            }
        );
        assert_eq!(parsed.config_file.as_deref(), Some("c.json"));
        assert_eq!(parsed.rules, RuleSelection::All);
        assert_eq!(
            parsed.mode,
            Mode::Scan {
                fail_on: Severity::Medium,
                report: Report::Json
            }
        );
    }

    #[test]
    fn rule_selection_and_failure_level_are_read() {
        let parsed = request("src --only nesting,magic --fail-on high --report json");
        assert_eq!(
            parsed.rules,
            RuleSelection::Only(BTreeSet::from([Rule::Nesting, Rule::Magic]))
        );
        assert_eq!(
            parsed.mode,
            Mode::Scan {
                fail_on: Severity::High,
                report: Report::Json
            }
        );
        assert_eq!(
            request("src --disable magic").rules,
            RuleSelection::AllExcept(BTreeSet::from([Rule::Magic]))
        );
    }

    #[test]
    fn a_repeated_rule_list_adds_up() {
        assert_eq!(
            request("src --disable nesting --disable magic,coherence").rules,
            RuleSelection::AllExcept(BTreeSet::from([
                Rule::Nesting,
                Rule::Magic,
                Rule::Coherence
            ]))
        );
        assert_eq!(
            request("--only magic src --only nesting").rules,
            RuleSelection::Only(BTreeSet::from([Rule::Nesting, Rule::Magic]))
        );
        assert_eq!(
            parse_words("src --disable nesting --disable wat"),
            Err("--disable: unknown rule wat (expected one of: nesting, complexity, cognitive, coherence, magic, parameters, inversion, primitive-obsession, match-opportunity, logical-control-flow, opaque-boolean, parse-dont-validate, error-shadowing, recovery-dominance, oversized-recovery-block, oversized-branch)".to_owned())
        );
    }

    #[test]
    fn the_report_format_is_read_by_name_or_alias_and_defaults_to_json() {
        let report = |line: &str| match request(line).mode {
            Mode::Scan { report, .. } => report,
            Mode::Diff { .. } => panic!("expected a scan"),
        };
        assert_eq!(report("src"), Report::Json);
        assert_eq!(report("src --report md"), Report::Markdown);
        assert_eq!(report("src --report markdown"), Report::Markdown);
        assert_eq!(report("src --report human"), Report::Human);
        assert_eq!(report("src --report sarif"), Report::Sarif);
    }

    #[test]
    fn help_and_version_win_over_invalid_arguments() {
        assert_eq!(parse_words("--bogus -h"), Ok(Invocation::Help));
        assert_eq!(parse_words("--bogus --version"), Ok(Invocation::Version));
    }

    #[test]
    fn invalid_command_lines_carry_the_reference_messages() {
        let expected = [
            ("src --bogus", "Unknown option: --bogus"),
            ("src --config", "Missing value for --config"),
            ("src --config --only nesting", "Missing value for --config"),
            ("src --high-nesting x", "Invalid integer for --high-nesting"),
            (
                "src --medium-nesting 1.5 --high-cognitive x",
                "Invalid integer for --high-cognitive",
            ),
            ("src --report xml", "Unsupported report format: xml"),
            (
                "src --fail-on urgent",
                "Unsupported --fail-on level: urgent (expected low, medium, or high)",
            ),
            (
                "src --only nesting --disable magic",
                "--only and --disable cannot be combined",
            ),
        ];
        for (line, message) in expected {
            assert_eq!(parse_words(line), Err(message.to_owned()), "{line}");
        }
        assert!(
            parse_words("src --only nseting")
                .unwrap_err()
                .starts_with("--only: unknown rule nseting")
        );
    }

    #[test]
    fn a_base_ref_asks_for_a_comparison_printed_as_markdown_unless_another_format_is_named() {
        let mode = |line: &str| request(line).mode;
        let diff = |format| Mode::Diff {
            base_ref: "origin/main".to_owned(),
            format,
        };
        assert_eq!(mode("--base-ref origin/main"), diff(DiffFormat::Markdown));
        assert_eq!(
            mode("--base-ref origin/main --report md src/a.py"),
            diff(DiffFormat::Markdown)
        );
        assert_eq!(
            mode("--base-ref origin/main --report json"),
            diff(DiffFormat::Json)
        );
        assert_eq!(
            mode("--base-ref origin/main --report sarif"),
            diff(DiffFormat::Json)
        );
        assert_eq!(
            mode("--base-ref origin/main --report human"),
            diff(DiffFormat::Markdown)
        );
        assert_eq!(
            parse_words("--base-ref main --fail-on low"),
            Err(
                "--fail-on applies to scan mode; with --base-ref the run fails on a worsened file"
                    .to_owned()
            )
        );
        assert_eq!(
            parse_words("src --base-ref"),
            Err("Missing value for --base-ref".to_owned())
        );
    }
}
