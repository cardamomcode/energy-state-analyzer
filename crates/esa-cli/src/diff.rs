//! # Diff
//!
//! Diff mode: the scores of changed files compared with their scores at a base revision, which
//! `git` supplies. A file without a base version is new, not an error.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use esa_core::report::SeverityCounts;
use esa_core::report::diff::{DiffEntry, FileScore, diff_entries};
use esa_core::text::js_trim;
use esa_core::violation::Violation;

use crate::project::Projects;
use crate::scan::ScanRoot;
use crate::source::{FileNames, analyze_named, is_supported, read_and_analyze};
use crate::{Failure, host, paths};

const GIT: &str = "git";
/// The most output the reference accepts from one `git` command; a base version larger than
/// this is treated as absent.
const LARGEST_GIT_OUTPUT: usize = 1024 * 1024;

/// What a comparison is run against.
pub struct Comparison<'a> {
    pub base_ref: &'a str,
    /// The files to compare; when empty, `git` names the changed files.
    pub paths: &'a [String],
    pub root: &'a ScanRoot<'a>,
}

/// The paths changed between the merge base of `base_ref` and `HEAD`, without deleted files.
///
/// invariant: the paths are relative to `directory` and name only files beneath it
/// (`--relative`), so a run inside a subdirectory of the repository compares that subdirectory,
/// as a scan there covers it. Without the flag `git` names paths from the repository's root,
/// which do not resolve from a subdirectory.
/// invariant: a failing `git` fails the run. What it wrote to standard error is passed on, and
/// the failure names the command, as the reference's does.
fn changed_files(base_ref: &str, directory: &Path) -> Result<Vec<String>, Failure> {
    let range = format!("{base_ref}...HEAD");
    let arguments = [
        "diff",
        "--name-only",
        "--relative",
        "--diff-filter=d",
        range.as_str(),
    ];
    let output = host::git(&arguments, directory)
        .map_err(|error| Failure::Analysis(format!("could not run {GIT}: {error}")))?;
    if !output.success {
        // Passing on what git said is best effort; the failure below is reported either way.
        let _ = io::stderr().write_all(&output.stderr);
        return Err(Failure::Analysis(format!(
            "Error: Command failed: {GIT} {}\n{}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\n')
        .map(js_trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// What tells `git show` that a path is relative to the working directory. Without it the path
/// is read from the repository's root.
const FROM_WORKING_DIRECTORY: &str = "./";

/// A file as a comparison knows it: the path it was named by and where that is on disk.
struct Candidate<'a> {
    named: &'a str,
    path: &'a Path,
}

/// A file's content at a revision, or `None` when `git` cannot show it there.
///
/// invariant: the file is looked up by its path from `directory`, whatever the spelling it was
/// named by and wherever `directory` is in the repository.
/// decision: a missing base version is the normal case of an added or renamed file, so git's
/// own complaint is discarded and one line says how the file is treated.
fn read_at(base_ref: &str, file: &Candidate, directory: &Path) -> Option<Vec<u8>> {
    let file_path = file.named;
    let from_directory = paths::slash_separated(&paths::relative(directory, file.path));
    let object = format!("{base_ref}:{FROM_WORKING_DIRECTORY}{from_directory}");
    let shown = host::git(&["show", &object], directory)
        .ok()
        .filter(|output| output.success && output.stdout.len() <= LARGEST_GIT_OUTPUT)
        .map(|output| output.stdout);
    if shown.is_none() {
        eprintln!(
            "energy-state-cli: could not read {file_path} at {base_ref} (new file or rename) — treating as new"
        );
    }
    shown
}

fn score_of(file_path: &str, violations: &[Violation]) -> FileScore {
    FileScore {
        file_path: file_path.to_owned(),
        score: SeverityCounts::of(violations).score(),
    }
}

/// The absolute path of a candidate that takes part: a supported file that exists and is not
/// ignored.
fn participant(file_path: &str, root: &ScanRoot) -> Option<PathBuf> {
    let path = paths::resolve(root.directory, file_path);
    (is_supported(file_path) && path.exists() && !root.ignores(&path)).then_some(path)
}

/// Compare each changed file's score with its score at the base revision, in the order the
/// files are named.
///
/// invariant: a file is reported under the path it was named by, and analyzed at both revisions
/// with the options of its project (`project`) and under its path from that project's root. The
/// project is read from the working tree, not from the base revision.
/// invariant: the first file that cannot be analyzed fails the run; no partial comparison is
/// returned.
pub fn compare(
    comparison: &Comparison,
    projects: &mut Projects,
) -> Result<Vec<DiffEntry>, Failure> {
    let directory = comparison.root.directory;
    let candidates = if comparison.paths.is_empty() {
        changed_files(comparison.base_ref, directory)?
    } else {
        comparison.paths.to_vec()
    };
    let (mut bases, mut heads) = (Vec::new(), Vec::new());
    for file_path in &candidates {
        let Some(path) = participant(file_path, comparison.root) else {
            continue;
        };
        let project = projects.of(&path).map_err(Failure::Usage)?;
        if project.ignores(&path) {
            continue;
        }
        let reported = project.name_of(&path);
        let names = FileNames {
            given: file_path,
            reported: &reported,
        };
        let head = read_and_analyze(names, &path, &project.options).map_err(Failure::Analysis)?;
        heads.push(score_of(file_path, &head));
        let candidate = Candidate {
            named: file_path,
            path: &path,
        };
        if let Some(source) = read_at(comparison.base_ref, &candidate, directory) {
            let base =
                analyze_named(names, &source, &project.options).map_err(Failure::Analysis)?;
            bases.push(score_of(file_path, &base));
        }
    }
    Ok(diff_entries(&bases, &heads))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::{Command, Stdio};

    use esa_core::options::Options;
    use esa_core::report::diff::Comparison as Status;

    use super::*;
    use crate::test_support::scratch_directory;

    const DEEP: &str = "def f(a, b):\n    if a:\n        if b:\n            if a > b:\n                if a > 2:\n                    return b\n    return a\n";
    const FLAT: &str = "def f(a, b):\n    return a\n";

    fn git(directory: &Path, arguments: &[&str]) {
        let status = Command::new(GIT)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(arguments)
            .current_dir(directory)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {arguments:?}");
    }

    fn write(file: &Path, text: &str) {
        fs::write(file, text).unwrap();
    }

    /// A repository whose base commit has `worse.py`, `better.py`, `gone.py`, and `notes.md`,
    /// and whose head changes each, deletes `gone.py`, and adds `added.py`.
    fn repository(name: &str) -> PathBuf {
        let directory = scratch_directory(name);
        git(&directory, &["init", "-q", "-b", "main"]);
        write(&directory.join("worse.py"), FLAT);
        write(&directory.join("better.py"), DEEP);
        write(&directory.join("gone.py"), FLAT);
        write(&directory.join("notes.md"), "base\n");
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        write(&directory.join("worse.py"), DEEP);
        write(&directory.join("better.py"), FLAT);
        write(&directory.join("added.py"), FLAT);
        write(&directory.join("notes.md"), "head\n");
        fs::remove_file(directory.join("gone.py")).unwrap();
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);
        directory
    }

    fn compared(
        directory: &Path,
        base_ref: &str,
        paths: &[&str],
        ignored: &[&str],
    ) -> Result<Vec<(String, Status)>, Failure> {
        let patterns: Vec<String> = ignored.iter().map(|pattern| pattern.to_string()).collect();
        let paths: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
        let root = ScanRoot {
            directory,
            ignore_patterns: &patterns,
        };
        let mut projects = Projects::new(directory, Options::default(), None);
        let entries = compare(
            &Comparison {
                base_ref,
                paths: &paths,
                root: &root,
            },
            &mut projects,
        )?;
        Ok(entries
            .into_iter()
            .map(|entry| (entry.file_path, entry.comparison))
            .collect())
    }

    fn names(entries: Vec<(String, Status)>) -> Vec<String> {
        entries
            .into_iter()
            .map(|(file_path, status)| format!("{file_path} {status:?}"))
            .collect()
    }

    #[test]
    fn changed_supported_files_are_compared_and_deleted_or_unsupported_ones_are_left_out() {
        let directory = repository("diff-changed");
        let found = names(compared(&directory, "main", &[], &[]).unwrap());
        assert_eq!(
            found,
            [
                "added.py New",
                "better.py Improved(4)",
                "worse.py Worsened(0)"
            ]
        );
    }

    #[test]
    fn named_paths_replace_the_changed_files_and_keep_their_spelling_and_order() {
        let directory = repository("diff-named");
        let found = names(
            compared(
                &directory,
                "main",
                &["./worse.py", "added.py", "missing.py"],
                &[],
            )
            .unwrap(),
        );
        assert_eq!(found, ["./worse.py Worsened(0)", "added.py New"]);
    }

    /// `repository` with a `pkg` directory holding the same kind of changes.
    fn repository_with_package(name: &str) -> PathBuf {
        let directory = scratch_directory(name);
        let package = directory.join("pkg");
        fs::create_dir_all(&package).unwrap();
        git(&directory, &["init", "-q", "-b", "main"]);
        write(&directory.join("top.py"), FLAT);
        write(&package.join("worse.py"), FLAT);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        write(&directory.join("top.py"), DEEP);
        write(&package.join("worse.py"), DEEP);
        write(&package.join("added.py"), FLAT);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);
        directory
    }

    #[test]
    fn a_run_inside_a_subdirectory_compares_the_changed_files_beneath_it() {
        let package = repository_with_package("diff-subdirectory").join("pkg");
        let found = names(compared(&package, "main", &[], &[]).unwrap());
        assert_eq!(found, ["added.py New", "worse.py Worsened(0)"]);
    }

    #[test]
    fn a_path_named_inside_a_subdirectory_is_read_at_the_base_from_there() {
        let package = repository_with_package("diff-subdirectory-named").join("pkg");
        let found = names(compared(&package, "main", &["worse.py", "../top.py"], &[]).unwrap());
        assert_eq!(found, ["worse.py Worsened(0)", "../top.py Worsened(0)"]);
    }

    #[test]
    fn an_ignored_file_takes_no_part() {
        let directory = repository("diff-ignored");
        let found = names(compared(&directory, "main", &[], &["worse.py"]).unwrap());
        assert_eq!(found, ["added.py New", "better.py Improved(4)"]);
    }

    #[test]
    fn an_unknown_base_ref_fails_the_run_and_names_the_command() {
        let directory = repository("diff-unknown-ref");
        let Err(Failure::Analysis(problem)) = compared(&directory, "nosuch", &[], &[]) else {
            panic!("expected a failed run");
        };
        assert!(
            problem.starts_with(
                "Error: Command failed: git diff --name-only --relative --diff-filter=d nosuch...HEAD\n"
            ),
            "{problem}"
        );
    }
}
