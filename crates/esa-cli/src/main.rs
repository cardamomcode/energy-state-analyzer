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
//! revision) → `hotspots` (ranking by history) → `duplicates` (comparing the files with each other) → this file (the two modes, printing, and the exit code).
//! `lsp` is the same analysis served to an editor (`--lsp`) and has a reading path of its own.

mod args;
mod config;
mod diff;
mod duplicates;
mod host;
mod hotspots;
mod ignore;
mod lsp;
mod parallel;
mod paths;
mod project;
mod scan;
mod source;
#[cfg(test)]
mod test_support;
mod threshold_flags;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::{env, fs};

use args::{DiffFormat, Invocation, Mode, Report, Request};
use esa_core::report::diff::{DiffEntry, diff_report, render_diff_markdown};
use esa_core::report::human::render_human;
use esa_core::report::markdown::render_markdown;
use esa_core::report::sarif::sarif_report;
use esa_core::report::total::CodebaseTotal;
use esa_core::report::{FileResult, SeverityCounts, render_json, scan_report};
use project::{Project, Projects};
use scan::ScanRoot;
use source::FileNames;

const USAGE: &str = "\
Usage: energy-state-analyzer <path...> [--report json|md|human|sarif] [options]              (scan files, directories, or dir/**/*.ext)
       energy-state-analyzer --base-ref <ref> [<path...>] [--report md|human|json] [options]  (diff HEAD against a base ref; md and human print the table)
       energy-state-analyzer --hotspots [<path...>] [--since 6.months] [--report md|json] [options]  (rank files by commits x score)
       energy-state-analyzer --duplicates [<path...>] [--min-tokens N] [--min-copies N] [--report md|json] [options]  (list code written more than once)
       energy-state-analyzer --lsp  (serve an editor: a language server on standard input and output)
Thresholds: --medium-nesting N --high-nesting N --medium-cyclomatic N --high-cyclomatic N --medium-cognitive N --high-cognitive N --medium-parameter-count N --high-parameter-count N
Options: --config <path> (read this .esaconfig.json instead of searching upward from the current directory)
         --fail-on low|medium|high (scan mode: lowest severity that exits 1; default medium)
         --top N | --full (scan mode, --report human: sections for the N highest-scoring files, default 50, or for every flagged file)
         --hotspots [--since <when>] [--min-commits N] [--max-files-per-commit N] (rank files that score badly and change often; --top N | --full apply, default 20)
         --duplicates [--min-tokens N] [--min-copies N] (list code that occurs in several places, differing only in names and literals; --top N | --full apply, default 20)
         --with-duplicates [--min-tokens N] [--min-copies N] (scan mode: add that list to the scan's report, the 20 groups that repeat the most; it fails nothing)
         --only <rules> | --disable <rules> (comma-separated report types, e.g. magic,coherence)
         --enable <rules> (rules that are off by default: impedance-mismatch)
         --include-test-files (also flag magic numbers, magic strings, and opaque booleans in test files)
         --help, --version
Exit codes: 0 no finding at or above --fail-on, 1 such a finding or a worsened file, 2 usage or configuration error";

/// The name messages call the program by: the command the documentation teaches. The binary
/// itself is `esa`, and the package also installs it as `energy-state-cli`.
pub const NAME: &str = "energy-state-analyzer";

/// The product's version: the workspace version, which equals the one in `package.json`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const EXIT_FINDINGS: u8 = 1;
const EXIT_USAGE: u8 = 2;
const EXIT_FAILURE: u8 = 3;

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
    let parsed = arguments().and_then(|arguments| {
        args::parse(&arguments)
            .map_err(|problems| Failure::Usage(problems.join(&format!("\n{NAME}: "))))
    });
    let request = match parsed {
        Ok(Invocation::Help) => return finish(USAGE, ExitCode::SUCCESS),
        Ok(Invocation::Version) => return finish(VERSION, ExitCode::SUCCESS),
        Ok(Invocation::LanguageServer) => return serve_editor(),
        Ok(Invocation::Run(request)) => request,
        Err(failure) => return fail(failure),
    };

    match run(&request) {
        Ok(Some(outcome)) => {
            let code = if outcome.blocking {
                ExitCode::from(EXIT_FINDINGS)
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

/// Serve an editor as a language server until it ends the conversation.
///
/// invariant: the exit code is the one the Language Server Protocol asks for: 0 after a shutdown
/// and an exit, and 1 after an exit without a shutdown or a closed input. A conversation that
/// broke off — a message that could not be read or written — is a failure, code 3.
fn serve_editor() -> ExitCode {
    match lsp::serve(&mut io::stdin().lock(), &mut io::stdout().lock()) {
        Ok(lsp::Ending::Orderly) => ExitCode::SUCCESS,
        Ok(lsp::Ending::Abrupt) => ExitCode::from(lsp::EXIT_WITHOUT_SHUTDOWN),
        Err(problem) => fail(Failure::Analysis(problem)),
    }
}

/// The scan in the requested format, without a trailing newline, with the duplicates of the
/// run when it listed them.
///
/// decision: in JSON the list is the `duplicates` member of the scan's report, so that what
/// reads the scan today reads it unchanged. In Markdown and in a human report it is a section
/// after the scan. SARIF has no form for it, and the arguments refuse the two together.
fn render(
    report: Report,
    results: &[FileResult],
    duplicates: Option<&duplicates::Listing>,
) -> String {
    let after = |scan: String| match duplicates {
        Some(listing) => format!("{scan}\n\n{}", listing.markdown()),
        None => scan,
    };
    match report {
        Report::Json => {
            let scan = scan_report(results);
            render_json(&match duplicates {
                Some(listing) => listing.added_to(scan),
                None => scan,
            })
        }
        Report::Markdown => after(render_markdown(results)),
        Report::Human(files) => after(render_human(results, files)),
        Report::Sarif => render_json(&sarif_report(results, VERSION)),
    }
}

fn render_diff(
    format: DiffFormat,
    entries: &[DiffEntry],
    base_ref: &str,
    total: Option<CodebaseTotal>,
) -> String {
    match format {
        DiffFormat::Markdown => render_diff_markdown(entries, base_ref, total),
        DiffFormat::Json => render_json(&diff_report(entries)),
    }
}

fn fail(failure: Failure) -> ExitCode {
    match failure {
        Failure::Usage(problem) => {
            eprintln!("{NAME}: {problem}");
            ExitCode::from(EXIT_USAGE)
        }
        Failure::Analysis(problem) => {
            eprintln!("{NAME} failed: {problem}");
            ExitCode::from(EXIT_FAILURE)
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
        Mode::Scan {
            fail_on,
            report,
            duplicates,
        } => {
            let results = scan_files(&request.paths, &root, &mut projects, &|_| true)?;
            let listing = match duplicates {
                Some(duplicates) => Some(duplicates::find(
                    duplicates,
                    request.include_test_files,
                    &request.paths,
                    &root,
                    &mut projects,
                )?),
                None => None,
            };
            // invariant: the duplicates of a scan fail nothing and change no score.
            Outcome {
                report: render(*report, &results, listing.as_ref()),
                blocking: SeverityCounts::total(&results).has_at_or_above(*fail_on),
            }
        }
        // invariant: a hotspots run reports and never fails: a ranking is not a gate.
        Mode::Hotspots(hotspots) => Outcome {
            report: hotspots::report(hotspots, &request.paths, &root, &mut projects)?,
            blocking: false,
        },
        // invariant: a duplicates run reports and never fails, and adds nothing to a score.
        Mode::Duplicates(duplicates) => Outcome {
            report: duplicates::find(
                duplicates,
                request.include_test_files,
                &request.paths,
                &root,
                &mut projects,
            )?
            .render(duplicates.format),
            blocking: false,
        },
        // invariant: only a file that got worse fails a comparison. Existing debt and new
        // files are reported and do not fail it.
        Mode::Diff { base_ref, format } => {
            let comparison = diff::Comparison {
                base_ref,
                paths: &request.paths,
                root: &root,
            };
            let entries = diff::compare(&comparison, &mut projects)?;
            // The total is read for the Markdown report only: the JSON rows are a list.
            let total = match format {
                DiffFormat::Markdown => diff::codebase_total(&comparison, &mut projects, &entries)?,
                DiffFormat::Json => None,
            };
            Outcome {
                report: render_diff(*format, &entries, base_ref, total),
                blocking: entries.iter().any(DiffEntry::is_worsened),
            }
        }
    };
    Ok(Some(outcome))
}

/// A file a scan analyzes, with what its project says about it.
struct Planned<'a> {
    file: &'a Path,
    /// The file's path from the scan's directory, as the platform writes it.
    given: String,
    /// The same path written with `/`, which the report names the file by.
    slashed: String,
    project: Arc<Project>,
}

impl Planned<'_> {
    fn analyze(&self) -> Result<FileResult, Failure> {
        let names = FileNames {
            given: &self.given,
            reported: &self.project.name_of(self.file),
        };
        source::read_and_analyze(names, self.file, &self.project.options)
            .map(|violations| FileResult {
                file_path: self.slashed.clone(),
                violations,
            })
            .map_err(Failure::Analysis)
    }
}

/// The files of `files` to analyze, in their order, and the failure that ended the planning
/// early, if one did.
///
/// decision: a project that cannot be read does not fail the run here. A file in front of it
/// that cannot be analyzed is the failure a run reports, as when the files were taken one at a
/// time, so the caller analyzes what was planned before it reports this one.
fn plan<'a>(
    files: &'a [PathBuf],
    root: &ScanRoot,
    projects: &mut Projects,
    wanted: &dyn Fn(&str) -> bool,
) -> (Vec<Planned<'a>>, Option<Failure>) {
    let mut planned = Vec::new();
    for file in files {
        let project = match projects.of(file) {
            Ok(project) => project,
            Err(unusable) => return (planned, Some(Failure::Usage(unusable))),
        };
        if project.ignores(file) {
            continue;
        }
        let given = paths::relative(root.directory, file);
        let slashed = paths::slash_separated(&given);
        if wanted(&slashed) {
            planned.push(Planned {
                file,
                given,
                slashed,
                project,
            });
        }
    }
    (planned, None)
}

/// Every supported file the inputs name that `wanted` accepts, analyzed, in report order and under
/// its path relative to the scan's directory. `wanted` is asked about that path, written with `/`,
/// before the file is read.
///
/// invariant: a file is analyzed with the options of its project and under its path from that
/// project's root, and left out when that project's `.esaignore` excludes it. The report still
/// names it by its path from the scan's directory.
/// invariant: every file's project is read, wanted or not, so an unusable nested configuration
/// fails the run whatever `wanted` answers.
/// invariant: the files are read and analyzed on several threads (`parallel`), and neither the
/// results nor the failure reported depend on that: the results are in the order of the files,
/// and the failure is that of the first file, in that order, which has one.
fn scan_files(
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<Vec<FileResult>, Failure> {
    let files = scan::supported_files(inputs, root).map_err(Failure::Analysis)?;
    let (planned, unplanned) = plan(&files, root, projects, wanted);
    let results = parallel::map_in_order(&planned, Planned::analyze)
        .into_iter()
        .collect::<Result<Vec<FileResult>, Failure>>()?;
    match unplanned {
        Some(failure) => Err(failure),
        None => Ok(results),
    }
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
    use crate::args::{Invocation, parse};
    use crate::test_support::scratch_directory;

    #[test]
    fn the_files_in_front_of_a_broken_nested_configuration_are_still_planned() {
        let directory = scratch_directory("planned-before-failure");
        fs::create_dir_all(directory.join("app")).unwrap();
        fs::write(directory.join("app/.esaconfig.json"), "{").unwrap();
        let files = [directory.join("a.py"), directory.join("app/b.py")];
        let Ok(Invocation::Run(request)) = parse(&[".".to_owned()]) else {
            panic!("not a run");
        };
        let mut projects = project::for_run(&request, &directory).unwrap();
        let root = ScanRoot {
            directory: &directory,
            ignore_patterns: &[],
        };

        let (planned, unplanned) = plan(&files, &root, &mut projects, &|_| true);

        let names: Vec<&str> = planned.iter().map(|file| file.slashed.as_str()).collect();
        assert_eq!(names, ["a.py"]);
        assert!(matches!(unplanned, Some(Failure::Usage(_))));
    }

    #[test]
    fn many_files_are_reported_in_the_order_they_are_found_in() {
        let directory = scratch_directory("many-files");
        for number in 0..200 {
            let source = format!("def f(x):\n    return x * {}\n", number + 100);
            fs::write(directory.join(format!("m{number:03}.py")), source).unwrap();
        }
        let Ok(Invocation::Run(request)) = parse(&[".".to_owned()]) else {
            panic!("not a run");
        };
        let mut projects = project::for_run(&request, &directory).unwrap();
        let root = ScanRoot {
            directory: &directory,
            ignore_patterns: &[],
        };
        let inputs = [".".to_owned()];

        let results = scan_files(&inputs, &root, &mut projects, &|_| true).unwrap();

        let found = scan::supported_files(&inputs, &root).unwrap();
        let expected: Vec<String> = found
            .iter()
            .map(|file| paths::slash_separated(&paths::relative(&directory, file)))
            .collect();
        let reported: Vec<&str> = results.iter().map(|r| r.file_path.as_str()).collect();
        assert_eq!(reported, expected);
        // Each file holds its own number, so a result under another file's name would show.
        for result in &results {
            let number: usize = result.file_path[1..4].parse().unwrap();
            assert!(
                result.violations[0]
                    .message
                    .contains(&(number + 100).to_string())
            );
        }
    }

    #[test]
    fn a_broken_nested_configuration_fails_a_scan_that_wants_none_of_its_files() {
        let directory = scratch_directory("unwanted-project");
        fs::create_dir_all(directory.join("app")).unwrap();
        fs::write(directory.join("app/.esaconfig.json"), "{").unwrap();
        fs::write(directory.join("app/a.py"), "x = 1\n").unwrap();
        let Ok(Invocation::Run(request)) = parse(&[".".to_owned()]) else {
            panic!("not a run");
        };
        let mut projects = project::for_run(&request, &directory).unwrap();
        let root = ScanRoot {
            directory: &directory,
            ignore_patterns: &[],
        };

        let scanned = scan_files(&[".".to_owned()], &root, &mut projects, &|_| false);

        assert!(matches!(scanned, Err(Failure::Usage(_))));
    }

    #[test]
    fn the_version_is_the_one_in_package_json() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../package.json");
        let package: Value = serde_json::from_str(&fs::read_to_string(manifest).unwrap()).unwrap();
        assert_eq!(package["version"], VERSION);
    }

    #[test]
    fn the_action_runs_this_version_unless_told_otherwise() {
        let action = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../action.yml");
        let text = fs::read_to_string(action).unwrap();
        // Once, so a release that also rewrote another input's default fails here.
        assert_eq!(text.matches(&format!("default: '{VERSION}'")).count(), 1);
    }

    #[test]
    fn the_readme_example_uses_the_action_of_this_version() {
        let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
        let text = fs::read_to_string(readme).unwrap();
        let action = "uses: cardamomcode/energy-state-analyzer@v";
        assert_eq!(text.matches(action).count(), 1);
        assert!(text.contains(&format!("{action}{VERSION}\n")));
    }
}
