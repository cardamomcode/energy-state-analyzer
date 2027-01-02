//! # Args
//!
//! Command-line parsing. Pure: tokens in, a request or every problem found out. The accepted
//! command line is the one `docs/cli.md` describes. The flags of a hotspots run and of a list of
//! duplicates are read in `hotspots` and `duplicates`.

mod duplicates;
mod hotspots;

use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use esa_core::options::{RuleSelection, parse_rule_names};
use esa_core::report::file_limit::FileLimit;
use esa_core::violation::Severity;
use letbang::{Validation, into_validation, validate_all, validation};

use self::duplicates::duplicates_request;
use self::hotspots::hotspots_request;
use crate::threshold_flags::{self, ThresholdFlags};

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

impl Request {
    /// The request of a command line that names no path and no flag: every rule, every threshold
    /// left to configuration, and a scan with the default report and failure level.
    pub fn without_flags() -> Self {
        Request {
            paths: Vec::new(),
            config_file: None,
            rules: RuleSelection::default(),
            nesting: ThresholdFlags::default(),
            cyclomatic: ThresholdFlags::default(),
            cognitive: ThresholdFlags::default(),
            parameter_count: ThresholdFlags::default(),
            include_test_files: false,
            mode: Mode::Scan {
                fail_on: DEFAULT_FAIL_ON,
                report: Report::Json,
                duplicates: None,
            },
        }
    }
}

/// What a run does with the files it analyzes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Report the findings of the named paths, and fail on a finding at or above `fail_on`.
    /// With `duplicates`, the report also lists the code that is written more than once in
    /// those paths, which fails nothing.
    Scan {
        fail_on: Severity,
        report: Report,
        duplicates: Option<DuplicatesRequest>,
    },
    /// Compare the scores of changed files with their scores at `base_ref`, and fail on a file
    /// that got worse.
    Diff {
        base_ref: String,
        format: DiffFormat,
    },
    /// Rank the files that score badly and also changed often in a window of history.
    Hotspots(HotspotsRequest),
    /// List the code that is written more than once in the named paths.
    Duplicates(DuplicatesRequest),
}

/// What a duplicates run looks for and how it prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicatesRequest {
    /// The fewest tokens a piece of code needs to be compared.
    pub min_tokens: usize,
    /// The fewest places a piece must occur in to be listed.
    pub min_copies: usize,
    pub limit: FileLimit,
    pub format: DiffFormat,
}

/// What a hotspots run asks of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotsRequest {
    /// How far back the window reaches, in the words `git log --since` reads.
    pub since: String,
    /// The fewest commits a file needs to be a hotspot.
    pub min_commits: usize,
    /// A commit that changes more files than this is a bulk change and is not counted.
    pub max_files_per_commit: usize,
    pub limit: FileLimit,
    pub format: DiffFormat,
}

/// The format a comparison or a hotspots list is printed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffFormat {
    /// The table for a pull-request comment; the default.
    Markdown,
    Json,
}

impl DiffFormat {
    /// The format a report flag asks for.
    ///
    /// decision: the Markdown table unless a format is named; `human` asks for something to read
    /// and gets the table too. `json` gives JSON, and so would `sarif`, which has no form for
    /// these and is refused before this is asked.
    fn of(report: Option<Report>) -> Self {
        match report {
            None | Some(Report::Markdown | Report::Human(_)) => Self::Markdown,
            Some(Report::Json | Report::Sarif) => Self::Json,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Version,
    /// Serve an editor as a language server on standard input and output.
    LanguageServer,
    /// Boxed, because a request is far larger than the other invocations.
    Run(Box<Request>),
}

/// Flags that take the following token as their value, besides the threshold flags.
const OTHER_VALUE_FLAGS: [&str; 13] = [
    "base-ref",
    "report",
    "config",
    "fail-on",
    "only",
    "disable",
    "enable",
    "top",
    "since",
    "min-commits",
    "max-files-per-commit",
    "min-tokens",
    "min-copies",
];
/// The flag that makes a run list duplicates and nothing else.
const DUPLICATES: &str = "duplicates";
/// The flag that adds the list of duplicates to a scan.
const WITH_DUPLICATES: &str = "with-duplicates";

/// Whether a flag takes the following token as its value.
fn takes_value(name: &str) -> bool {
    OTHER_VALUE_FLAGS.contains(&name) || threshold_flags::names().iter().any(|flag| flag == name)
}

/// Flags that stand alone, with no value.
const BOOLEAN_FLAGS: [&str; 5] = [
    "include-test-files",
    "full",
    "hotspots",
    DUPLICATES,
    WITH_DUPLICATES,
];
const INCLUDE_TEST_FILES: &str = "include-test-files";
/// Flags whose value is a list of rule names.
const LIST_FLAGS: [&str; 3] = ["only", "disable", "enable"];
/// What separates the names of a list.
const LIST_SEPARATOR: &str = ",";
const FLAG_PREFIX: &str = "--";
/// The flag that starts the language server.
const LANGUAGE_SERVER: &str = "--lsp";
const DEFAULT_FAIL_ON: Severity = Severity::Medium;

type Flags = BTreeMap<String, String>;

/// Parse the arguments that follow the program name, or name every problem found in them.
///
/// decision: problems are collected in three rounds, and a round with a problem is the last: the
/// flags themselves, then the value of each, then how the flags go together. A later round reads
/// what an earlier one found, so going on would report problems that are only its consequences,
/// such as `--min-tokens` without the `--duplicates` that was misspelled.
/// invariant: `--help`, `-h`, and `--version` are answered before any validation, so they work
/// beside arguments that would otherwise be rejected.
pub fn parse(arguments: &[String]) -> Validation<Invocation, String> {
    if arguments
        .iter()
        .any(|argument| matches!(argument.as_str(), "--help" | "-h"))
    {
        return Ok(Invocation::Help);
    }
    if arguments.iter().any(|argument| argument == "--version") {
        return Ok(Invocation::Version);
    }
    if arguments.iter().any(|argument| argument == LANGUAGE_SERVER) {
        return into_validation(language_server(arguments));
    }

    validation! {
        let! (paths, flags) = split(arguments);

        let! thresholds = thresholds(&flags);
        and! files = file_limit(&flags);
        and! report = report(&flags);
        and! fail_on = fail_on(&flags);
        and! rules = rules(&flags);

        let! _ = refuse_file_limit_outside_human(&flags, report);
        and! _ = refuse_sarif_outside_scan(&flags, report);
        and! hotspots = hotspots_request(&flags, report, files);
        and! duplicates = duplicates_request(&flags, report, files);

        let given = |measure: &str| ThresholdFlags::of(measure, |name| thresholds.get(name).copied());
        let scan = ScanFlags { fail_on, report };
        return Invocation::Run(Box::new(Request {
            paths,
            config_file: flags.get("config").cloned(),
            rules,
            nesting: given("nesting"),
            cyclomatic: given("cyclomatic"),
            cognitive: given("cognitive"),
            parameter_count: given("parameter-count"),
            include_test_files: flags.contains_key(INCLUDE_TEST_FILES),
            mode: mode(&flags, scan, hotspots, duplicates),
        }));
    }
}

/// The flags of a scan that have a default, each absent when not given.
struct ScanFlags {
    fail_on: Option<Severity>,
    report: Option<Report>,
}

/// What the run does, from flags that are known to go together.
///
/// decision: a scan is printed as JSON unless a format is named.
fn mode(
    flags: &Flags,
    scan: ScanFlags,
    hotspots: Option<HotspotsRequest>,
    duplicates: Option<DuplicatesRequest>,
) -> Mode {
    match (duplicates, hotspots, flags.get("base-ref")) {
        (Some(request), _, _) if flags.contains_key(WITH_DUPLICATES) => Mode::Scan {
            fail_on: scan.fail_on.unwrap_or(DEFAULT_FAIL_ON),
            report: scan.report.unwrap_or(Report::Json),
            duplicates: Some(request),
        },
        (Some(request), _, _) => Mode::Duplicates(request),
        (None, Some(request), _) => Mode::Hotspots(request),
        (None, None, Some(base_ref)) => Mode::Diff {
            base_ref: base_ref.clone(),
            format: DiffFormat::of(scan.report),
        },
        (None, None, None) => Mode::Scan {
            fail_on: scan.fail_on.unwrap_or(DEFAULT_FAIL_ON),
            report: scan.report.unwrap_or(Report::Json),
            duplicates: None,
        },
    }
}

/// The value of every threshold flag that is given, by the flag's name, or a problem for each that
/// is no integer, in the order of `threshold_flags::names`.
fn thresholds(flags: &Flags) -> Validation<BTreeMap<String, i64>, String> {
    let given = threshold_flags::names()
        .into_iter()
        .filter_map(|name| flags.get(&name).map(|value| (name, value)));
    validate_all(given, |(name, value)| match integer(value) {
        Some(threshold) => Ok((name, threshold)),
        None => Err(format!("Invalid integer for --{name}")),
    })
    .map(|given| given.into_iter().collect())
}

/// The report format that is named, or `None` when none is.
///
/// invariant: a file limit that cannot be read is no problem here; `file_limit` names it.
fn report(flags: &Flags) -> Result<Option<Report>, String> {
    let files = file_limit(flags).ok().flatten();
    flags
        .get("report")
        .map(|name| Report::from_name(name, files.unwrap_or(FileLimit::DEFAULT)))
        .transpose()
}

/// Refuse SARIF for anything but a plain scan.
///
/// decision: SARIF has no form for a comparison, a ranking, or a group of places, so asking for
/// it is an error and not a quiet substitute.
/// invariant: one wrong format is one problem, also where several modes are asked for at once.
fn refuse_sarif_outside_scan(flags: &Flags, report: Option<Report>) -> Result<(), String> {
    if report != Some(Report::Sarif) {
        return Ok(());
    }
    let mode = ["base-ref", "hotspots", DUPLICATES]
        .into_iter()
        .find(|name| flags.contains_key(*name));
    match mode {
        Some(mode) => Err(format!(
            "--report sarif applies to scan mode; with --{mode} use --report json or md"
        )),
        None if flags.contains_key(WITH_DUPLICATES) => Err(format!(
            "--report sarif has no form for duplicates; with --{WITH_DUPLICATES} use --report json, md, or human"
        )),
        None => Ok(()),
    }
}

/// Refuse every one of `names` that is given, each with what `problem` says of it.
fn refuse_given(
    flags: &Flags,
    names: &[&str],
    problem: impl Fn(&str) -> String,
) -> Validation<(), String> {
    let given = names.iter().filter(|name| flags.contains_key(**name));
    validate_all(given, |name| Err(problem(name))).map(|_: Vec<()>| ())
}

/// The invocation of a command line that holds `--lsp`.
///
/// decision: the server is started by a flag, like the other modes, and not by a word: a word
/// would be read as the name of a path to scan.
/// invariant: `--lsp` stands alone. A path or another flag beside it is refused by name, because
/// the server reads its documents from the client and its settings from `.esaconfig.json`, and
/// would otherwise ignore the argument without a word.
fn language_server(arguments: &[String]) -> Result<Invocation, String> {
    match arguments
        .iter()
        .find(|argument| *argument != LANGUAGE_SERVER)
    {
        Some(other) => Err(format!("--lsp takes no other argument: {other}")),
        None => Ok(Invocation::LanguageServer),
    }
}

/// The format a scan is printed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// The structured report for scripts and agents; the default.
    Json,
    /// The compact table of scores per file.
    Markdown,
    /// The longer prioritized report for a reader, with a section for the files the limit names.
    Human(FileLimit),
    /// The code-scanning interchange format.
    Sarif,
}

impl Report {
    /// The report a name asks for. `files` is the limit a human report applies and is unused by
    /// the others.
    fn from_name(name: &str, files: FileLimit) -> Result<Self, String> {
        match name {
            "json" => Ok(Self::Json),
            "md" | "markdown" => Ok(Self::Markdown),
            "human" => Ok(Self::Human(files)),
            "sarif" => Ok(Self::Sarif),
            other => Err(format!("Unsupported report format: {other}")),
        }
    }
}

/// Separate positional paths from flags, or name every flag that is unknown or lacks its value.
///
/// invariant: a repeated flag keeps its last value, except a list of rules (`--only`,
/// `--disable`, `--enable`), whose repeats add up. `--disable nesting --disable magic` switches both off;
/// keeping the last would switch `nesting` back on without a word.
fn split(arguments: &[String]) -> Validation<(Vec<String>, Flags), String> {
    let (mut paths, mut flags, mut problems) = (Vec::new(), Flags::new(), Vec::new());
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match argument.strip_prefix(FLAG_PREFIX) {
            None => paths.push(argument.clone()),
            Some(name) if BOOLEAN_FLAGS.contains(&name) => {
                flags.insert(name.to_owned(), "true".to_owned());
            }
            Some(name) if takes_value(name) => {
                let value = remaining
                    .clone()
                    .next()
                    .filter(|value| !value.starts_with(FLAG_PREFIX));
                let Some(value) = value else {
                    problems.push(format!("Missing value for --{name}"));
                    continue;
                };
                remaining.next();
                let value = match flags.get(name) {
                    Some(earlier) if LIST_FLAGS.contains(&name) => {
                        format!("{earlier}{LIST_SEPARATOR}{value}")
                    }
                    _ => value.clone(),
                };
                flags.insert(name.to_owned(), value);
            }
            Some(_) => problems.push(format!("Unknown option: {argument}")),
        }
    }
    if problems.is_empty() {
        Ok((paths, flags))
    } else {
        Err(problems)
    }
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
        (Some(_), false) if flags.contains_key("hotspots") => {
            Err("--fail-on applies to scan mode; --hotspots never fails the run".to_owned())
        }
        (Some(_), false) if flags.contains_key(DUPLICATES) => {
            Err("--fail-on applies to scan mode; --duplicates never fails the run".to_owned())
        }
        (Some(value), false) => Severity::from_name(value).map(Some).ok_or_else(|| {
            format!("Unsupported --fail-on level: {value} (expected low, medium, or high)")
        }),
        (None, _) => Ok(None),
    }
}

/// A positive integer flag, or its default when the flag is absent.
fn count_flag(flags: &Flags, name: &str, default: usize) -> Result<usize, String> {
    match flags.get(name) {
        None => Ok(default),
        Some(value) => value
            .trim()
            .parse::<NonZeroUsize>()
            .map(NonZeroUsize::get)
            .map_err(|_| {
                format!("Invalid value for --{name}: {value} (expected a positive integer)")
            }),
    }
}

/// The limit `--top` or `--full` names, or `None` when neither is given.
fn file_limit(flags: &Flags) -> Result<Option<FileLimit>, String> {
    match (flags.get("top"), flags.contains_key("full")) {
        (Some(_), true) => Err("--top and --full cannot be combined".to_owned()),
        (None, true) => Ok(Some(FileLimit::Every)),
        (Some(value), false) => value
            .trim()
            .parse::<NonZeroUsize>()
            .map(|files| Some(FileLimit::Worst(files)))
            .map_err(|_| format!("Invalid value for --top: {value} (expected a positive integer)")),
        (None, false) => Ok(None),
    }
}

/// Refuse `--top` and `--full` where no human report is printed.
///
/// decision: the limit is refused by name and not ignored, because a reader who asks for the
/// worst 10 files from a JSON report would otherwise get all of them and assume 10 was the
/// whole scan.
fn refuse_file_limit_outside_human(flags: &Flags, report: Option<Report>) -> Result<(), String> {
    let scan_with_human_report = !flags.contains_key("base-ref")
        && (flags.contains_key("hotspots")
            || flags.contains_key(DUPLICATES)
            || matches!(report, Some(Report::Human(_))));
    match ["top", "full"]
        .into_iter()
        .find(|name| flags.contains_key(*name))
    {
        Some(name) if !scan_with_human_report => {
            Err(format!("--{name} applies to scan mode with --report human"))
        }
        _ => Ok(()),
    }
}

/// The rules a command line selects.
///
/// decision: `--only` stands alone. It names the whole selection, an opt-in rule included, so
/// `--disable` or `--enable` beside it would say the same thing twice or contradict it.
/// `--enable` and `--disable` combine: one adds opt-in rules, the other takes rules away.
fn rules(flags: &Flags) -> Validation<RuleSelection, String> {
    let named = |flag: &str| {
        flags
            .get(flag)
            .map_or(Ok(std::collections::BTreeSet::new()), |names| {
                parse_rule_names(names).map_err(|problem| format!("--{flag}: {problem}"))
            })
    };
    let other = ["disable", "enable"]
        .into_iter()
        .find(|flag| flags.contains_key(*flag));
    match (flags.contains_key("only"), other) {
        (true, Some(other)) => Err(vec![format!("--only and --{other} cannot be combined")]),
        (true, None) => into_validation(named("only").map(RuleSelection::Only)),
        (false, _) => validation! {
            let! enabled = named("enable");
            and! disabled = named("disable");
            return RuleSelection::Standard { enabled, disabled };
        },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use esa_core::violation::Rule;

    use super::duplicates::DEFAULT_DUPLICATES;
    use super::hotspots::DEFAULT_HOTSPOTS;
    use super::*;

    #[test]
    fn a_command_line_without_arguments_is_the_request_without_flags() {
        assert_eq!(
            parse(&[]),
            Ok(Invocation::Run(Box::new(Request::without_flags())))
        );
    }

    #[test]
    fn the_language_server_flag_stands_alone() {
        assert_eq!(parse_words("--lsp"), Ok(Invocation::LanguageServer));
        assert_eq!(
            parse_words("--lsp src"),
            Err("--lsp takes no other argument: src".to_owned())
        );
        assert_eq!(
            parse_words("--high-nesting 4 --lsp"),
            Err("--lsp takes no other argument: --high-nesting".to_owned())
        );
        assert_eq!(parse_words("--lsp --help"), Ok(Invocation::Help));
    }

    /// The invocation, or its problems with a line for each.
    fn parse_words(line: &str) -> Result<Invocation, String> {
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&words).map_err(|problems| problems.join("\n"))
    }

    /// The problems a command line has, a line for each.
    fn problems(line: &str) -> Vec<String> {
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&words).unwrap_err()
    }

    #[test]
    fn every_flag_that_cannot_be_read_is_named() {
        assert_eq!(
            problems("src --bogus --config --high-nesting x --report"),
            [
                "Unknown option: --bogus",
                "Missing value for --config",
                "Missing value for --report"
            ]
        );
    }

    #[test]
    fn every_invalid_value_is_named() {
        let named = problems(
            "--medium-nesting y --high-nesting x --top z --report nope --fail-on wat --enable a --disable b",
        );
        let expected = [
            "Invalid integer for --high-nesting",
            "Invalid integer for --medium-nesting",
            "Invalid value for --top: z",
            "Unsupported report format: nope",
            "Unsupported --fail-on level: wat",
            "--enable: unknown rule a",
            "--disable: unknown rule b",
        ];
        assert_eq!(named.len(), expected.len(), "{named:?}");
        for (problem, start) in named.iter().zip(expected) {
            assert!(problem.starts_with(start), "{problem}");
        }
    }

    #[test]
    fn every_flag_that_does_not_go_with_the_others_is_named() {
        assert_eq!(
            problems("src --top 3 --since 1.week --min-tokens 5"),
            [
                "--top applies to scan mode with --report human",
                "--since applies to --hotspots",
                "--min-tokens applies to --duplicates and --with-duplicates"
            ]
        );
        assert_eq!(
            problems("--hotspots --min-commits 0 --max-files-per-commit x"),
            [
                "Invalid value for --min-commits: 0 (expected a positive integer)",
                "Invalid value for --max-files-per-commit: x (expected a positive integer)"
            ]
        );
    }

    #[test]
    fn a_mode_names_its_conflicts_and_its_invalid_values_together() {
        assert_eq!(
            problems("--hotspots --base-ref main --report sarif --min-commits x"),
            [
                "--report sarif applies to scan mode; with --base-ref use --report json or md",
                "--hotspots and --base-ref cannot be combined",
                "Invalid value for --min-commits: x (expected a positive integer)"
            ]
        );
        assert_eq!(
            problems("--duplicates --base-ref main --hotspots --min-tokens 0 --min-copies x"),
            [
                "--hotspots and --base-ref cannot be combined",
                "--duplicates and --base-ref cannot be combined",
                "--duplicates and --hotspots cannot be combined",
                "Invalid value for --min-tokens: 0 (expected a positive integer)",
                "Invalid value for --min-copies: x (expected a positive integer)"
            ]
        );
    }

    #[test]
    fn every_flag_without_its_mode_is_named() {
        assert_eq!(
            problems("src --since 1.week --min-commits 3 --min-tokens 5 --min-copies 2"),
            [
                "--since applies to --hotspots",
                "--min-commits applies to --hotspots",
                "--min-tokens applies to --duplicates and --with-duplicates",
                "--min-copies applies to --duplicates and --with-duplicates"
            ]
        );
    }

    #[test]
    fn a_problem_that_only_follows_from_another_is_not_named() {
        assert_eq!(
            problems("src --duplicate --min-tokens 5"),
            ["Unknown option: --duplicate"]
        );
        assert_eq!(
            problems("src --report humn --top 3"),
            ["Unsupported report format: humn"]
        );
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
        assert_eq!(parsed.rules, RuleSelection::default());
        assert_eq!(
            parsed.mode,
            Mode::Scan {
                fail_on: Severity::Medium,
                report: Report::Json,
                duplicates: None,
            }
        );
    }

    #[test]
    fn enable_switches_an_opt_in_rule_on_beside_what_disable_switches_off() {
        assert_eq!(
            request("src --enable impedance-mismatch --disable magic").rules,
            RuleSelection::Standard {
                enabled: BTreeSet::from([Rule::ImpedanceMismatch]),
                disabled: BTreeSet::from([Rule::Magic]),
            }
        );
        assert_eq!(
            parse_words("src --enable wat").map(|_| ()),
            Err("--enable: unknown rule wat (expected one of: nesting, complexity, cognitive, coherence, magic, parameters, inversion, primitive-obsession, match-opportunity, logical-control-flow, opaque-boolean, parse-dont-validate, oversized-block, impedance-mismatch)".to_owned())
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
                report: Report::Json,
                duplicates: None,
            }
        );
        assert_eq!(
            request("src --disable magic").rules,
            RuleSelection::all_except(BTreeSet::from([Rule::Magic]))
        );
    }

    #[test]
    fn a_repeated_rule_list_adds_up() {
        assert_eq!(
            request("src --disable nesting --disable magic,coherence").rules,
            RuleSelection::all_except(BTreeSet::from([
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
            Err("--disable: unknown rule wat (expected one of: nesting, complexity, cognitive, coherence, magic, parameters, inversion, primitive-obsession, match-opportunity, logical-control-flow, opaque-boolean, parse-dont-validate, oversized-block, impedance-mismatch)".to_owned())
        );
    }

    #[test]
    fn a_human_report_shows_the_worst_fifty_files_unless_top_or_full_says_otherwise() {
        let files = |line: &str| match request(line).mode {
            Mode::Scan {
                report: Report::Human(files),
                ..
            } => files,
            other => panic!("expected a human scan, got {other:?}"),
        };
        let top = |count: usize| FileLimit::Worst(NonZeroUsize::new(count).unwrap());
        assert_eq!(files("src --report human"), top(50));
        assert_eq!(files("src --report human --top 7"), top(7));
        assert_eq!(files("src --top 7 --report human"), top(7));
        assert_eq!(files("src --report human --top 1 --top 3"), top(3));
        assert_eq!(files("src --report human --full"), FileLimit::Every);
    }

    #[test]
    fn top_and_full_are_refused_when_they_cannot_be_honoured() {
        for line in [
            "src --top 3",
            "src --full",
            "src --report json --top 3",
            "src --report md --full",
            "src --report sarif --top 3",
            "--base-ref main --report human --top 3",
            "--base-ref main --full",
        ] {
            let flag = if line.contains("--top") {
                "top"
            } else {
                "full"
            };
            assert_eq!(
                parse_words(line),
                Err(format!("--{flag} applies to scan mode with --report human")),
                "{line}"
            );
        }
        assert_eq!(
            parse_words("src --report human --top 3 --full"),
            Err("--top and --full cannot be combined".to_owned())
        );
        assert_eq!(
            parse_words("src --top 3 --full"),
            Err("--top and --full cannot be combined".to_owned())
        );
    }

    #[test]
    fn top_takes_a_positive_integer() {
        for value in ["0", "-1", "many", "2.5"] {
            let words = ["src", "--report", "human", "--top", value]
                .map(str::to_owned)
                .to_vec();
            assert_eq!(
                parse(&words),
                Err(vec![format!(
                    "Invalid value for --top: {value} (expected a positive integer)"
                )]),
                "{value:?}"
            );
        }
        assert_eq!(
            parse_words("src --report human --top"),
            Err("Missing value for --top".to_owned())
        );
    }

    #[test]
    fn the_report_format_is_read_by_name_or_alias_and_defaults_to_json() {
        let report = |line: &str| match request(line).mode {
            Mode::Scan { report, .. } => report,
            Mode::Diff { .. } | Mode::Hotspots(_) | Mode::Duplicates(_) => {
                panic!("expected a scan")
            }
        };
        assert_eq!(report("src"), Report::Json);
        assert_eq!(report("src --report md"), Report::Markdown);
        assert_eq!(report("src --report markdown"), Report::Markdown);
        assert_eq!(
            report("src --report human"),
            Report::Human(FileLimit::DEFAULT)
        );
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
                "src --medium-nesting 1.5",
                "Invalid integer for --medium-nesting",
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
            (
                "src --only nesting --enable impedance-mismatch",
                "--only and --enable cannot be combined",
            ),
            ("src --enable", "Missing value for --enable"),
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
            parse_words("--base-ref origin/main --report sarif"),
            Err(
                "--report sarif applies to scan mode; with --base-ref use --report json or md"
                    .to_owned()
            )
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

    fn hotspots(line: &str) -> HotspotsRequest {
        match request(line).mode {
            Mode::Hotspots(request) => request,
            other => panic!("expected hotspots mode, got {other:?}"),
        }
    }

    #[test]
    fn hotspots_mode_has_defaults_and_reads_its_flags() {
        let defaults = hotspots("--hotspots");
        assert_eq!(defaults.since, "6.months");
        assert_eq!(
            (defaults.min_commits, defaults.max_files_per_commit),
            (2, 50)
        );
        assert_eq!(defaults.format, DiffFormat::Markdown);
        assert_eq!(defaults.limit, FileLimit::Worst(DEFAULT_HOTSPOTS));
        let named = hotspots(
            "src --hotspots --since 2025-01-01 --min-commits 5 --max-files-per-commit 9 --full --report json",
        );
        assert_eq!(named.since, "2025-01-01");
        assert_eq!((named.min_commits, named.max_files_per_commit), (5, 9));
        assert_eq!(
            (named.limit, named.format),
            (FileLimit::Every, DiffFormat::Json)
        );
        assert_eq!(
            hotspots("--hotspots --top 3").limit,
            FileLimit::Worst(NonZeroUsize::new(3).unwrap())
        );
    }

    #[test]
    fn hotspots_mode_refuses_what_does_not_apply_to_it() {
        for (line, problem) in [
            (
                "--hotspots --base-ref main",
                "--hotspots and --base-ref cannot be combined",
            ),
            (
                "--hotspots --report sarif",
                "--report sarif applies to scan mode; with --hotspots use --report json or md",
            ),
            (
                "--hotspots --fail-on low",
                "--fail-on applies to scan mode; --hotspots never fails the run",
            ),
            ("src --since 1.week", "--since applies to --hotspots"),
            ("src --min-commits 3", "--min-commits applies to --hotspots"),
            (
                "--hotspots --min-commits 0",
                "Invalid value for --min-commits: 0 (expected a positive integer)",
            ),
            (
                "--hotspots --max-files-per-commit x",
                "Invalid value for --max-files-per-commit: x (expected a positive integer)",
            ),
        ] {
            assert_eq!(parse_words(line), Err(problem.to_owned()), "{line}");
        }
    }

    fn duplicates(line: &str) -> DuplicatesRequest {
        match request(line).mode {
            Mode::Duplicates(request) => request,
            other => panic!("expected duplicates mode, got {other:?}"),
        }
    }

    #[test]
    fn duplicates_mode_has_defaults_and_reads_its_flags() {
        let defaults = duplicates("--duplicates");
        assert_eq!((defaults.min_tokens, defaults.min_copies), (30, 3));
        assert_eq!(defaults.format, DiffFormat::Markdown);
        assert_eq!(defaults.limit, FileLimit::Worst(DEFAULT_DUPLICATES));

        let named =
            duplicates("src --duplicates --min-tokens 60 --min-copies 2 --full --report json");
        assert_eq!((named.min_tokens, named.min_copies), (60, 2));
        assert_eq!(named.format, DiffFormat::Json);
        assert_eq!(named.limit, FileLimit::Every);
    }

    #[test]
    fn a_scan_with_duplicates_is_the_scan_and_the_list() {
        let scan = |line: &str| match request(line).mode {
            Mode::Scan {
                fail_on,
                report,
                duplicates: Some(duplicates),
            } => (fail_on, report, duplicates),
            other => panic!("expected a scan with duplicates, got {other:?}"),
        };

        let (fail_on, report, duplicates) = scan("src --with-duplicates");
        assert_eq!((fail_on, report), (Severity::Medium, Report::Json));
        assert_eq!(duplicates.format, DiffFormat::Json);
        assert_eq!((duplicates.min_tokens, duplicates.min_copies), (30, 3));

        let (fail_on, report, duplicates) =
            scan("src --with-duplicates --min-tokens 50 --fail-on high --report md");
        assert_eq!((fail_on, report), (Severity::High, Report::Markdown));
        assert_eq!(duplicates.format, DiffFormat::Markdown);
        assert_eq!(duplicates.min_tokens, 50);
        assert_eq!(duplicates.limit, FileLimit::Worst(DEFAULT_DUPLICATES));
    }

    #[test]
    fn duplicates_mode_refuses_what_does_not_apply_to_it() {
        for (line, problem) in [
            (
                "--duplicates --base-ref main",
                "--duplicates and --base-ref cannot be combined",
            ),
            (
                "--duplicates --hotspots",
                "--duplicates and --hotspots cannot be combined",
            ),
            (
                "--duplicates --report sarif",
                "--report sarif applies to scan mode; with --duplicates use --report json or md",
            ),
            (
                "--duplicates --fail-on low",
                "--fail-on applies to scan mode; --duplicates never fails the run",
            ),
            (
                "src --min-tokens 30",
                "--min-tokens applies to --duplicates and --with-duplicates",
            ),
            (
                "src --min-copies 2",
                "--min-copies applies to --duplicates and --with-duplicates",
            ),
            (
                "src --duplicates --with-duplicates",
                "--duplicates and --with-duplicates cannot be combined",
            ),
            (
                "src --with-duplicates --base-ref main",
                "--with-duplicates and --base-ref cannot be combined",
            ),
            (
                "src --with-duplicates --report sarif",
                "--report sarif has no form for duplicates; with --with-duplicates use --report json, md, or human",
            ),
            (
                "--duplicates --min-copies 0",
                "Invalid value for --min-copies: 0 (expected a positive integer)",
            ),
        ] {
            assert_eq!(parse_words(line), Err(problem.to_owned()), "{line}");
        }
    }
}
