//! # esa
//!
//! The command line of Energy State Analyzer (`docs/cli.md`). The output parity harness pins its
//! reports and exit codes with the golden files (`parity/README.md`).
//!
//! It covers scanning files, directories, and
//! `dir/**/*.ext` wildcards, comparing with a base revision (`--base-ref`), `.esaignore`, the
//! report formats, `--only`, `--disable`, `--fail-on`, `--include-test-files`, and every rule
//! with its settings from flags and `.esaconfig.json`, for every language.
//!
//! Reading path: `args` (what was asked) → `config` and `ignore` (project files) → `project`
//! (which of them govern a file) → `scan` (which files) → `source` (reading and analyzing one file) → `diff` (comparing with a base
//! revision) → this file (the two modes, printing, and the exit code).

mod args;
mod config;
mod diff;
mod host;
mod ignore;
mod paths;
mod project;
mod scan;
mod source;
#[cfg(test)]
mod test_support;
mod threshold_flags;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use args::{DiffFormat, Invocation, Mode, Report, Request};
use esa_core::analyze::rules_without_detector;
use esa_core::report::diff::{DiffEntry, diff_report, render_diff_markdown};
use esa_core::report::human::render_human;
use esa_core::report::markdown::render_markdown;
use esa_core::report::sarif::sarif_report;
use esa_core::report::{FileResult, SeverityCounts, render_json, scan_report};
use project::Projects;
use scan::ScanRoot;
use source::FileNames;

const USAGE: &str = "\
Usage: energy-state-cli <path...> [--report json|md|human|sarif] [options]        (scan files, directories, or dir/**/*.ext)
       energy-state-cli --base-ref <ref> [<path...>] [--report json|md] [options]  (diff HEAD against a base ref)
Thresholds: --medium-nesting N --high-nesting N --medium-cyclomatic N --high-cyclomatic N --medium-cognitive N --high-cognitive N --medium-parameter-count N --high-parameter-count N
Options: --config <path> (read this .esaconfig.json instead of searching upward from the current directory)
         --fail-on low|medium|high (scan mode: lowest severity that exits 1; default medium)
         --only <rules> | --disable <rules> (comma-separated report types, e.g. magic,coherence)
         --include-test-files (also flag magic numbers, magic strings, and opaque booleans in test files)
         --help, --version
Exit codes: 0 no finding at or above --fail-on, 1 such a finding or a worsened file, 2 usage or configuration error";

/// The product's version: the workspace version, which equals the one in `package.json`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

const EXIT_FINDINGS_OR_FAILURE: u8 = 1;
const EXIT_USAGE: u8 = 2;

/// Why a run produced no report.
#[derive(Debug)]
enum Failure {
    /// The request cannot be run as given: exit code 2.
    Usage(String),
    /// The request was valid but a file could not be read or analyzed: exit code 1.
    Analysis(String),
}

/// A run's report and whether it fails the run.
struct Outcome {
    report: String,
    blocking: bool,
}

/// The arguments after the program name, or the first one that is not Unicode.
///
/// decision: an argument that is not Unicode is refused. Every path this program reports is
/// text, so such a path could not be named in a report, and reading the arguments as text
/// regardless ends the program with a panic.
fn arguments() -> Result<Vec<String>, Failure> {
    env::args_os()
        .skip(1)
        .map(|argument| {
            argument.into_string().map_err(|argument| {
                Failure::Usage(format!(
                    "an argument is not valid Unicode: {}",
                    argument.to_string_lossy()
                ))
            })
        })
        .collect()
}

/// Write one line to standard output.
///
/// decision: a reader that closes the pipe early, as `head` does, has what it wanted. That is
/// not a failure of the run, so nothing more is written and the exit code is the one the run
/// earned. Any other failure to write is reported.
fn print(text: &str) -> Result<(), Failure> {
    match writeln!(io::stdout().lock(), "{text}") {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(Failure::Analysis(format!(
            "could not write to standard output: {error}"
        ))),
        _ => Ok(()),
    }
}

/// Print `text` and exit with `code`, or with the failure to print it.
fn finish(text: &str, code: ExitCode) -> ExitCode {
    match print(text) {
        Ok(()) => code,
        Err(failure) => fail(failure),
    }
}

fn main() -> ExitCode {
    let request =
        match arguments().and_then(|arguments| args::parse(&arguments).map_err(Failure::Usage)) {
            Ok(Invocation::Help) => return finish(USAGE, ExitCode::SUCCESS),
            Ok(Invocation::Version) => return finish(VERSION, ExitCode::SUCCESS),
            Ok(Invocation::Run(request)) => request,
            Err(failure) => return fail(failure),
        };

    match run(&request) {
        Ok(Some(outcome)) => {
            let code = if outcome.blocking {
                ExitCode::from(EXIT_FINDINGS_OR_FAILURE)
            } else {
                ExitCode::SUCCESS
            };
            finish(&outcome.report, code)
        }
        Ok(None) => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
        Err(failure) => fail(failure),
    }
}

/// The scan in the requested format, without a trailing newline.
fn render(report: Report, results: &[FileResult]) -> String {
    match report {
        Report::Json => render_json(&scan_report(results)),
        Report::Markdown => render_markdown(results),
        Report::Human => render_human(results),
        Report::Sarif => render_json(&sarif_report(&with_uri_paths(results), VERSION)),
    }
}

/// The results with each file named as SARIF needs it.
///
/// invariant: a SARIF location is a URI, so its path is spelled with `/` on every platform. The
/// other formats name a file as the platform spells it (`src\a.py` on Windows).
fn with_uri_paths(results: &[FileResult]) -> Vec<FileResult> {
    results
        .iter()
        .map(|result| FileResult {
            file_path: paths::slash_separated(&result.file_path),
            violations: result.violations.clone(),
        })
        .collect()
}

fn render_diff(format: DiffFormat, entries: &[DiffEntry], base_ref: &str) -> String {
    match format {
        DiffFormat::Markdown => render_diff_markdown(entries, base_ref),
        DiffFormat::Json => render_json(&diff_report(entries)),
    }
}

fn fail(failure: Failure) -> ExitCode {
    match failure {
        Failure::Usage(problem) => {
            eprintln!("energy-state-cli: {problem}");
            ExitCode::from(EXIT_USAGE)
        }
        Failure::Analysis(problem) => {
            eprintln!("energy-state-cli failed: {problem}");
            ExitCode::from(EXIT_FINDINGS_OR_FAILURE)
        }
    }
}

/// Run a request: validate its paths, resolve its options, then scan or compare. `None` means
/// a scan that names no path, which is answered with the usage text.
///
/// invariant: a failure yields no report at all — the files analyzed before it are not printed.
/// invariant: paths and configuration are checked in both modes, and before a scan without
/// paths is turned away.
fn run(request: &Request) -> Result<Option<Outcome>, Failure> {
    let directory = host::working_directory()
        .map_err(|error| Failure::Analysis(format!("no working directory: {error}")))?;
    validate_paths(&request.paths, &directory)?;
    let mut projects = project::for_run(request, &directory).map_err(Failure::Usage)?;
    let missing = rules_without_detector(&request.rules);
    if !missing.is_empty() {
        let names: Vec<&str> = missing.into_iter().map(|rule| rule.name()).collect();
        return Err(Failure::Usage(format!(
            "these rules are not supported by the native analyzer yet: {} (leave them out with --disable or --only)",
            names.join(", ")
        )));
    }
    if request.paths.is_empty() && matches!(request.mode, Mode::Scan { .. }) {
        return Ok(None);
    }

    let ignore_patterns =
        ignore::load_patterns(&directory, ignore::FILE_NAME).map_err(Failure::Usage)?;
    let root = ScanRoot {
        directory: &directory,
        ignore_patterns: &ignore_patterns,
    };
    let outcome = match &request.mode {
        Mode::Scan { fail_on, report } => {
            let results = scan_files(&request.paths, &root, &mut projects)?;
            Outcome {
                report: render(*report, &results),
                blocking: SeverityCounts::total(&results).has_at_or_above(*fail_on),
            }
        }
        // invariant: only a file that got worse fails a comparison. Existing debt and new
        // files are reported and do not fail it.
        Mode::Diff { base_ref, format } => {
            let entries = diff::compare(
                &diff::Comparison {
                    base_ref,
                    paths: &request.paths,
                    root: &root,
                },
                &mut projects,
            )?;
            Outcome {
                report: render_diff(*format, &entries, base_ref),
                blocking: entries.iter().any(DiffEntry::is_worsened),
            }
        }
    };
    Ok(Some(outcome))
}

/// Every supported file the inputs name, analyzed, in report order and under its path relative
/// to the scan's directory.
///
/// invariant: a file is analyzed with the options of its project and under its path from that
/// project's root, and left out when that project's `.esaignore` excludes it. The report still
/// names it by its path from the scan's directory.
fn scan_files(
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
) -> Result<Vec<FileResult>, Failure> {
    let files = scan::supported_files(inputs, root).map_err(Failure::Analysis)?;
    let mut results = Vec::new();
    for file in &files {
        let project = projects.of(file).map_err(Failure::Usage)?;
        if project.ignores(file) {
            continue;
        }
        let file_path = paths::relative(root.directory, file);
        let names = FileNames {
            given: &file_path,
            reported: &project.name_of(file),
        };
        let violations =
            source::read_and_analyze(names, file, &project.options).map_err(Failure::Analysis)?;
        results.push(FileResult {
            file_path,
            violations,
        });
    }
    Ok(results)
}

/// Reject a named path that cannot contribute a file: one that does not exist, or a file whose
/// suffix no grammar handles. A wildcard is never rejected; it may match nothing.
///
/// invariant: only a path the file system reports as absent is "not found". Any other failure
/// to look at it, such as a directory above it that may not be searched, is reported as itself.
fn validate_paths(inputs: &[String], directory: &Path) -> Result<(), Failure> {
    for input in inputs {
        if scan::is_wildcard(input) {
            continue;
        }
        let path = paths::resolve(directory, input);
        match fs::metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(Failure::Usage(format!("Input path not found: {input}")));
            }
            Err(error) => {
                return Err(Failure::Analysis(format!(
                    "Could not read {input}: {error}"
                )));
            }
            Ok(metadata) if metadata.is_file() && !source::is_supported(input) => {
                return Err(Failure::Usage(format!("Unsupported input file: {input}")));
            }
            Ok(_) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn the_version_is_the_one_in_package_json() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../package.json");
        let package: Value = serde_json::from_str(&fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(package["version"], VERSION);
    }
}
