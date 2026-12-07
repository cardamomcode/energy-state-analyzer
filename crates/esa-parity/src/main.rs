//! # esa-parity
//!
//! Golden-file parity harness for Energy State Analyzer implementations.
//!
//! The published command line and report formats are the contract a second implementation must
//! keep. This tool pins that contract: `bless` records what the reference implementation prints for
//! every case in `parity/cases.json`, and `check` runs any analyzer command over the same cases and
//! reports where its output departs from the record.
//!
//! Reading path: `manifest` (what a case is) → `snapshot` (how a run becomes documents) → `compare`
//! (how two snapshots are judged) → this file (the effects that connect them).

mod analyzer;
mod cli;
mod compare;
mod golden;
mod manifest;
mod path;
mod snapshot;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, thread};

use analyzer::Analyzer;
use cli::{Invocation, Mode, Request};
use manifest::{Case, ReportFormat};
use path::RelativePath;
use snapshot::Snapshot;

const MANIFEST_FILE: &str = "parity/cases.json";
const GOLDEN_DIRECTORY: &str = "parity/golden";
const CONFIG_FILE: &str = "parity/empty.esaconfig.json";

const EXIT_DIFFERENT: u8 = 1;
const EXIT_ERROR: u8 = 2;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let result = match cli::parse(&arguments) {
        Ok(Invocation::Help) => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Run(request)) => run(&request),
        Err(problem) => Err(format!("{problem}\n\n{}", cli::USAGE)),
    };
    match result {
        Ok(Verdict::Same) => ExitCode::SUCCESS,
        Ok(Verdict::Different) => ExitCode::from(EXIT_DIFFERENT),
        Err(problem) => {
            eprintln!("esa-parity: {problem}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}

/// Whether every checked case agreed with its golden snapshot. A `bless` run is always `Same`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Same,
    Different,
}

/// What marks a scan path as a pattern the analyzer expands itself.
const WILDCARD: char = '*';

/// One case to execute: the paths the analyzer scans, which differ from the case's own under
/// `--only`.
struct Planned<'a> {
    case: &'a Case,
    paths: Vec<RelativePath>,
}

fn run(request: &Request) -> Result<Verdict, String> {
    let root = request.root.clone().unwrap_or_else(|| PathBuf::from("."));
    let root = fs::canonicalize(&root)
        .map_err(|error| format!("cannot open root {}: {error}", root.display()))?;
    let manifest_path = root.join(MANIFEST_FILE);
    let manifest_text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let manifest =
        manifest::parse(&manifest_text).map_err(|problem| format!("{MANIFEST_FILE}: {problem}"))?;

    let analyzer = analyzer_for(request.analyzer.as_deref(), &root);
    let only = match &request.mode {
        Mode::Check { only } => only.as_ref(),
        Mode::Bless => None,
    };
    let planned: Vec<Planned> = select(&manifest.cases, &request.cases)?
        .into_iter()
        .filter_map(|case| {
            let paths = scan_paths(case, only)?;
            // A wildcard names no single path, so there is nothing to look for.
            let present = paths.iter().all(|path| {
                path.as_str().contains(WILDCARD)
                    || root.join(case.corpus.as_str()).join(path.as_str()).exists()
            });
            present.then_some(Planned { case, paths })
        })
        .collect();
    if planned.is_empty() {
        return Err("no case applies to this selection".to_owned());
    }

    let fresh = run_all(&planned, &analyzer, &root);
    let settled: Vec<Result<Verdict, String>> = planned
        .iter()
        .zip(fresh)
        .map(|(plan, snapshot)| {
            let name = plan.case.name.as_str();
            snapshot
                .and_then(|snapshot| settle(name, &snapshot, &request.mode, &root))
                .map_err(|problem| format!("case {name}: {problem}"))
        })
        .collect();

    // decision: a case that cannot be run or read does not stop the others — an implementation
    // that lacks one report format still gets a verdict on every case it can run.
    let problems: Vec<&str> = settled
        .iter()
        .filter_map(|result| result.as_ref().err().map(String::as_str))
        .collect();
    if !problems.is_empty() {
        return Err(problems.join("\nesa-parity: "));
    }
    let different = settled.contains(&Ok(Verdict::Different));
    Ok(if different {
        Verdict::Different
    } else {
        Verdict::Same
    })
}

/// Apply the mode to one case's fresh snapshot and print the result: store it as golden, or
/// compare it with the stored golden snapshot.
fn settle(name: &str, fresh: &Snapshot, mode: &Mode, root: &Path) -> Result<Verdict, String> {
    let directory = root.join(GOLDEN_DIRECTORY).join(name);
    let io_problem = |error| format!("{}: {error}", directory.display());
    match mode {
        Mode::Bless => {
            golden::store(&directory, fresh).map_err(io_problem)?;
            println!("{name}: wrote {}", compare::document_count(fresh.len()));
            Ok(Verdict::Same)
        }
        Mode::Check { only } => {
            let golden = golden::load(&directory).map_err(io_problem)?;
            let (golden, fresh) = match only {
                Some(directory) => (
                    compare::under(&golden, directory),
                    compare::under(fresh, directory),
                ),
                None => (golden, fresh.clone()),
            };
            println!("{}", compare::report(name, &golden, &fresh));
            Ok(if golden == fresh {
                Verdict::Same
            } else {
                Verdict::Different
            })
        }
    }
}

/// Where `cargo build --release -p esa-cli` puts the native analyzer, from the repository root.
const NATIVE_ANALYZER: &str = "target/release/esa";

/// The analyzer command to run: the one given after `--`, else the native analyzer built in
/// `root` (`cargo build --release -p esa-cli`).
///
/// decision: the native analyzer is the default because the golden files are recorded from it.
/// Another implementation, such as the F# build (`node <root>/dist/cli.js`), is named after `--`.
fn analyzer_for(command: Option<&[String]>, root: &Path) -> Analyzer {
    match command.and_then(|words| words.split_first()) {
        Some((program, leading)) => Analyzer {
            program: program.into(),
            leading_arguments: leading.iter().map(OsString::from).collect(),
        },
        None => Analyzer {
            program: root
                .join(NATIVE_ANALYZER)
                .with_extension(std::env::consts::EXE_EXTENSION)
                .into_os_string(),
            leading_arguments: Vec::new(),
        },
    }
}

/// The cases named by `--case`, in manifest order, or every case when none is named.
fn select<'a>(cases: &'a [Case], names: &[String]) -> Result<Vec<&'a Case>, String> {
    match names
        .iter()
        .find(|name| !cases.iter().any(|case| case.name.as_str() == *name))
    {
        Some(unknown) => Err(format!("no case named {unknown:?} in {MANIFEST_FILE}")),
        None => Ok(cases
            .iter()
            .filter(|case| names.is_empty() || names.iter().any(|name| case.name.as_str() == name))
            .collect()),
    }
}

/// The paths to scan for `case`, or `None` when the case does not take part in a narrowed check.
///
/// decision: `--only` applies to JSON cases that scan their whole corpus, because only those split
/// into per-file documents that a narrowed run can be compared with. A whole-report case or a case
/// with its own paths is skipped rather than compared against a report of different extent.
fn scan_paths(case: &Case, only: Option<&RelativePath>) -> Option<Vec<RelativePath>> {
    match only {
        None => Some(case.paths.clone()),
        Some(directory) => {
            let whole_corpus = case.paths == [RelativePath::current_dir()];
            (case.report == ReportFormat::Json && whole_corpus).then(|| vec![directory.clone()])
        }
    }
}

/// The analyzer arguments for one case.
///
/// invariant: every run names `parity/empty.esaconfig.json` with `--config`, so the analyzer never
/// searches parent directories and a configuration file above the checkout cannot change a result.
fn arguments(plan: &Planned, root: &Path) -> Vec<OsString> {
    let paths = plan.paths.iter().map(|path| OsString::from(path.as_str()));
    let report = ["--report", plan.case.report.flag_value()].map(OsString::from);
    let extra = plan.case.args.iter().map(OsString::from);
    let config = [
        OsString::from("--config"),
        root.join(CONFIG_FILE).into_os_string(),
    ];
    paths.chain(report).chain(extra).chain(config).collect()
}

/// Run every planned case and render its output, one thread per case, results in plan order.
fn run_all(planned: &[Planned], analyzer: &Analyzer, root: &Path) -> Vec<Result<Snapshot, String>> {
    let run_one = |plan: &Planned| {
        let outcome = analyzer.run(
            &root.join(plan.case.corpus.as_str()),
            &arguments(plan, root),
        )?;
        snapshot::snapshot(plan.case.report, &outcome)
    };
    thread::scope(|scope| {
        let handles: Vec<_> = planned
            .iter()
            .map(|plan| scope.spawn(|| run_one(plan)))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("the case thread panicked".to_owned()))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cases() -> Vec<Case> {
        manifest::parse(
            r#"{"cases":[
                {"name":"all","corpus":"fixtures","report":"json","args":["--include-test-files"]},
                {"name":"text","corpus":"fixtures","report":"md"},
                {"name":"part","corpus":"fixtures","paths":["python"],"report":"json"}]}"#,
        )
        .unwrap()
        .cases
    }

    #[test]
    fn arguments_put_paths_first_and_always_name_the_empty_config() {
        let cases = cases();
        let plan = Planned {
            case: &cases[0],
            paths: cases[0].paths.clone(),
        };

        let arguments = arguments(&plan, Path::new("/repo"));

        assert_eq!(
            arguments,
            [
                ".",
                "--report",
                "json",
                "--include-test-files",
                "--config",
                "/repo/parity/empty.esaconfig.json"
            ]
        );
    }

    #[test]
    fn a_narrowed_check_keeps_only_whole_corpus_json_cases() {
        let cases = cases();
        let python = RelativePath::try_from("python").unwrap();

        let narrowed: Vec<_> = cases
            .iter()
            .map(|case| scan_paths(case, Some(&python)))
            .collect();

        assert_eq!(narrowed, [Some(vec![python]), None, None]);
        assert_eq!(scan_paths(&cases[2], None), Some(cases[2].paths.clone()));
    }

    #[test]
    fn case_selection_keeps_manifest_order_and_rejects_unknown_names() {
        let cases = cases();
        let names = |selected: Vec<&Case>| {
            selected
                .iter()
                .map(|case| case.name.to_string())
                .collect::<Vec<_>>()
        };

        assert_eq!(names(select(&cases, &[]).unwrap()), ["all", "text", "part"]);
        assert_eq!(
            names(select(&cases, &["part".to_owned(), "all".to_owned()]).unwrap()),
            ["all", "part"]
        );
        assert!(select(&cases, &["nope".to_owned()]).is_err());
    }

    #[test]
    fn the_default_analyzer_is_the_native_one_built_in_the_root() {
        let default = analyzer_for(None, Path::new("/repo"));
        let expected = Path::new("/repo/target/release/esa")
            .with_extension(std::env::consts::EXE_EXTENSION)
            .into_os_string();
        assert_eq!(
            (default.program, default.leading_arguments),
            (expected, Vec::new())
        );

        let custom = analyzer_for(
            Some(&["/bin/esa".to_owned(), "--x".to_owned()]),
            Path::new("/repo"),
        );
        assert_eq!(
            (custom.program, custom.leading_arguments),
            ("/bin/esa".into(), vec!["--x".into()])
        );
    }
}
