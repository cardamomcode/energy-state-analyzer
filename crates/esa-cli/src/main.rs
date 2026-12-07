//! # esa
//!
//! The command line of the native Energy State Analyzer. It accepts the reference CLI's command
//! line (`docs/cli.md`) and prints the same reports with the same exit codes, so the output parity
//! harness can check it against the golden files (`parity/README.md`).
//!
//! Every part of the reference command line is implemented: scanning files, directories, and
//! `dir/**/*.ext` wildcards, comparing with a base revision (`--base-ref`), `.esaignore`, the
//! report formats, `--only`, `--disable`, `--fail-on`, `--include-test-files`, and every rule
//! with its settings from flags and `.esaconfig.json`, for every language.
//!
//! Reading path: `args` (what was asked) → `config` and `ignore` (project files) → `scan` (which
//! files) → `source` (reading and analyzing one file) → `diff` (comparing with a base
//! revision) → this file (the two modes, printing, and the exit code).

mod args;
mod config;
mod diff;
mod host;
mod ignore;
mod paths;
mod scan;
mod source;
#[cfg(test)]
mod test_support;
mod threshold_flags;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use args::{DiffFormat, Invocation, Mode, Report, Request};
use esa_core::analyze::rules_without_detector;
use esa_core::options::Options;
use esa_core::report::diff::{DiffEntry, diff_report, render_diff_markdown};
use esa_core::report::human::render_human;
use esa_core::report::markdown::render_markdown;
use esa_core::report::sarif::sarif_report;
use esa_core::report::{FileResult, SeverityCounts, render_json, scan_report};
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

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let request = match args::parse(&arguments) {
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("{VERSION}");
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Run(request)) => request,
        Err(problem) => return fail(Failure::Usage(problem)),
    };

    match run(&request) {
        Ok(Some(outcome)) => {
            println!("{}", outcome.report);
            if outcome.blocking {
                ExitCode::from(EXIT_FINDINGS_OR_FAILURE)
            } else {
                ExitCode::SUCCESS
            }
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
        Report::Sarif => render_json(&sarif_report(results, VERSION)),
    }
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
    validate_paths(&request.paths, &directory).map_err(Failure::Usage)?;
    let options = resolve_options(request, &directory).map_err(Failure::Usage)?;
    let missing = rules_without_detector(&options.rules);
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

    let io_failure = |error| Failure::Analysis(format!("{error}"));
    let ignore_patterns = ignore::load_patterns(&directory).map_err(io_failure)?;
    let root = ScanRoot {
        directory: &directory,
        ignore_patterns: &ignore_patterns,
    };
    let outcome = match &request.mode {
        Mode::Scan { fail_on, report } => {
            let results = scan_files(&request.paths, &root, &options)?;
            Outcome {
                report: render(*report, &results),
                blocking: SeverityCounts::total(&results).has_at_or_above(*fail_on),
            }
        }
        // invariant: only a file that got worse fails a comparison. Existing debt and new
        // files are reported and do not fail it.
        Mode::Diff { base_ref, format } => {
            let entries = diff::compare(&diff::Comparison {
                base_ref,
                paths: &request.paths,
                root: &root,
                options: &options,
            })?;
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
fn scan_files(
    inputs: &[String],
    root: &ScanRoot,
    options: &Options,
) -> Result<Vec<FileResult>, Failure> {
    let files = scan::supported_files(inputs, root)
        .map_err(|error| Failure::Analysis(format!("{error}")))?;
    files
        .iter()
        .map(|file| {
            let file_path = paths::relative(root.directory, file);
            let names = FileNames {
                given: &file.to_string_lossy(),
                reported: &file_path,
            };
            source::read_and_analyze(names, file, options)
                .map(|violations| FileResult {
                    file_path: file_path.clone(),
                    violations,
                })
                .map_err(Failure::Analysis)
        })
        .collect()
}

/// Reject a named path that cannot contribute a file: one that does not exist, or a file whose
/// suffix no grammar handles. A wildcard is never rejected; it may match nothing.
fn validate_paths(inputs: &[String], directory: &Path) -> Result<(), String> {
    for input in inputs {
        if scan::is_wildcard(input) {
            continue;
        }
        let path = paths::resolve(directory, input);
        match fs::metadata(&path) {
            Err(_) => return Err(format!("Input path not found: {input}")),
            Ok(metadata) if metadata.is_file() && !source::is_supported(input) => {
                return Err(format!("Unsupported input file: {input}"));
            }
            Ok(_) => {}
        }
    }
    Ok(())
}

/// The options of a run: built-in defaults, then the configuration file, then command-line flags.
fn resolve_options(request: &Request, directory: &Path) -> Result<Options, String> {
    let config_file: Option<PathBuf> = match &request.config_file {
        // Kept as given, so an error names the path the user typed.
        Some(path) => Some(PathBuf::from(path)),
        None => config::find(directory),
    };
    let mut options = match config_file {
        Some(path) => config::load(&path, directory)?,
        None => Options::default(),
    };
    options.rules = request.rules.clone();
    options.nesting = request.nesting.over(options.nesting);
    options.cyclomatic = request.cyclomatic.over(options.cyclomatic);
    options.cognitive = request.cognitive.over(options.cognitive);
    options.parameter_count = request.parameter_count.over(options.parameter_count);
    options.magic_number.include_test_files = request.include_test_files;
    options.magic_string.include_test_files = request.include_test_files;
    options.opaque_boolean.include_test_files = request.include_test_files;
    Ok(options)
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
