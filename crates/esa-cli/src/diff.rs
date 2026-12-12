//! # Diff
//!
//! Diff mode: the scores of changed files compared with their scores at a base revision, which
//! `git` supplies. A file without a base version is new, not an error.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use esa_core::report::SeverityCounts;
use esa_core::report::diff::{DiffEntry, FileScore, diff_entries};
use esa_core::report::entropy::CodebaseEntropy;
use esa_core::violation::Violation;

use crate::NAME;
use crate::host::GIT;
use crate::project::Projects;
use crate::scan::{self, ScanRoot};
use crate::source::{FileNames, analyze_named, is_supported, read_and_analyze};
use crate::{Failure, host, paths};

/// What separates and ends the paths `git` prints with `-z`.
const NUL: char = '\0';
/// What opens an option of `git`.
const OPTION_MARK: char = '-';

/// What a comparison is run against.
pub struct Comparison<'a> {
    pub base_ref: &'a str,
    /// The files, directories, and wildcards to compare; when empty, `git` names the changed
    /// files.
    pub paths: &'a [String],
    pub root: &'a ScanRoot<'a>,
}

/// Run `git`, or say that it could not be started.
fn run_git(arguments: &[&str], directory: &Path) -> Result<host::GitOutput, Failure> {
    host::git(arguments, directory)
        .map_err(|error| Failure::Analysis(format!("could not run {GIT}: {error}")))
}

/// Refuse a base revision that cannot be compared with.
///
/// decision: the revision is checked once, before any file is read. Without the check a
/// misspelled revision, a directory outside a repository, and a file that is new all look the
/// same to `git show`, and every named file would be reported as new: a comparison that can
/// never fail.
/// invariant: a revision that starts with `-` is refused before `git` sees it, where it would
/// be read as an option. No revision is spelled that way.
fn verify_base(base_ref: &str, directory: &Path) -> Result<(), Failure> {
    if base_ref.starts_with(OPTION_MARK) {
        return Err(Failure::Usage(format!(
            "--base-ref must name a revision, not an option: {base_ref}"
        )));
    }
    let commit = format!("{base_ref}^{{commit}}");
    let output = run_git(&["rev-parse", "--verify", "--quiet", &commit], directory)?;
    if output.success {
        return Ok(());
    }
    // Passing on what git said is best effort; the failure below is reported either way.
    let _ = io::stderr().write_all(&output.stderr);
    Err(Failure::Analysis(format!(
        "cannot compare with {base_ref}: {GIT} finds no such commit from this directory"
    )))
}

/// The paths changed between the merge base of `base_ref` and `HEAD`, as `git diff` lists them
/// with `filter` and `extra` flags.
///
/// invariant: the paths are relative to `directory` and name only files beneath it
/// (`--relative`), so a run inside a subdirectory of the repository compares that subdirectory,
/// as a scan there covers it. Without the flag `git` names paths from the repository's root,
/// which do not resolve from a subdirectory.
/// invariant: the paths are read as `git` ends them with NUL (`-z`), byte for byte. Without the
/// flag `git` quotes a name that is not ASCII, and the quoted name is no file.
/// invariant: a failing `git` fails the run. What it wrote to standard error is passed on, and
/// the failure names the command.
fn git_paths(base_ref: &str, directory: &Path, flags: &[&str]) -> Result<Vec<String>, Failure> {
    let range = format!("{base_ref}...HEAD");
    let mut arguments = vec!["diff", "--name-only", "-z", "--relative"];
    arguments.extend_from_slice(flags);
    arguments.push(range.as_str());
    let output = run_git(&arguments, directory)?;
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
        .split(NUL)
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The paths changed between the merge base and `HEAD`, without deleted files.
fn changed_files(base_ref: &str, directory: &Path) -> Result<Vec<String>, Failure> {
    git_paths(base_ref, directory, &["--diff-filter=d"])
}

/// The paths that exist at the merge base and not at `HEAD`.
///
/// invariant: a rename is its old path deleted and its new path added (`--no-renames`), so the
/// old path is listed here and the new one is a new file in the comparison. With rename
/// detection the old path would be named by neither list.
fn deleted_files(base_ref: &str, directory: &Path) -> Result<Vec<String>, Failure> {
    git_paths(base_ref, directory, &["--no-renames", "--diff-filter=D"])
}

/// What tells `git show` that a path is relative to the working directory. Without it the path
/// is read from the repository's root.
const FROM_WORKING_DIRECTORY: &str = "./";

/// A file that takes part in a comparison: the path it is reported under, from the comparison's
/// directory, and where it is on disk.
struct Candidate {
    reported: String,
    path: PathBuf,
}

/// A file's content at the base revision, or `None` when the revision has no such file.
///
/// invariant: the file is looked up by its path from `directory`, wherever `directory` is in
/// the repository.
/// invariant: the revision is known to exist (`verify_base`), so a `git show` that fails means
/// the file is not in it.
/// decision: a missing base version is the normal case of an added or renamed file, so git's
/// own complaint is discarded and one line says how the file is treated.
fn read_at(base_ref: &str, file: &Candidate, directory: &Path) -> Result<Option<Vec<u8>>, Failure> {
    let from_directory = paths::slash_separated(&paths::relative(directory, &file.path));
    let object = format!("{base_ref}:{FROM_WORKING_DIRECTORY}{from_directory}");
    let output = run_git(&["show", &object], directory)?;
    if !output.success {
        eprintln!(
            "{NAME}: could not read {} at {base_ref} (new file or rename) — treating as new",
            file.reported
        );
    }
    Ok(output.success.then_some(output.stdout))
}

fn score_of(file_path: &str, violations: &[Violation]) -> FileScore {
    FileScore {
        file_path: file_path.to_owned(),
        score: SeverityCounts::of(violations).score(),
    }
}

/// The files a comparison covers, each under its path from the comparison's directory.
///
/// invariant: named paths are read as a scan reads them: a directory stands for the supported
/// files beneath it, a wildcard for those it matches, and the files are distinct and in report
/// order however they were named. Without named paths the files are those `git` lists as
/// changed, in its order, that are supported, exist, and are not ignored.
fn candidates(comparison: &Comparison) -> Result<Vec<Candidate>, Failure> {
    let root = comparison.root;
    if comparison.paths.is_empty() {
        return Ok(changed_files(comparison.base_ref, root.directory)?
            .into_iter()
            .filter(|file_path| is_supported(file_path))
            .map(|file_path| Candidate {
                path: paths::resolve(root.directory, &file_path),
                reported: file_path,
            })
            .filter(|file| file.path.exists() && !root.ignores(&file.path))
            .collect());
    }
    let files = scan::supported_files(comparison.paths, root).map_err(Failure::Analysis)?;
    Ok(files
        .into_iter()
        .map(|path| Candidate {
            reported: paths::slash_separated(&paths::relative(root.directory, &path)),
            path,
        })
        .collect())
}

/// Compare each file's score with its score at the base revision.
///
/// invariant: a file is analyzed at both revisions with the options of its project (`project`)
/// and under its path from that project's root. The project is read from the working tree, not
/// from the base revision.
/// invariant: the first file that cannot be analyzed fails the run; no partial comparison is
/// returned.
pub fn compare(
    comparison: &Comparison,
    projects: &mut Projects,
) -> Result<Vec<DiffEntry>, Failure> {
    let directory = comparison.root.directory;
    verify_base(comparison.base_ref, directory)?;
    let (mut bases, mut heads) = (Vec::new(), Vec::new());
    for file in candidates(comparison)? {
        let project = projects.of(&file.path).map_err(Failure::Usage)?;
        if project.ignores(&file.path) {
            continue;
        }
        let names = FileNames {
            given: &file.reported,
            reported: &project.name_of(&file.path),
        };
        let head =
            read_and_analyze(names, &file.path, &project.options).map_err(Failure::Analysis)?;
        heads.push(score_of(&file.reported, &head));
        if let Some(source) = read_at(comparison.base_ref, &file, directory)? {
            let base =
                analyze_named(names, &source, &project.options).map_err(Failure::Analysis)?;
            bases.push(score_of(&file.reported, &base));
        }
    }
    Ok(diff_entries(&bases, &heads))
}

/// The score a deleted file had at the base, or 0 when the scan would not have covered it.
fn deleted_base_score(
    comparison: &Comparison,
    projects: &mut Projects,
    reported: String,
) -> Result<usize, Failure> {
    let root = comparison.root;
    let path = paths::resolve(root.directory, &reported);
    let slashed = paths::slash_separated(&reported);
    if !is_supported(&reported) || scan::is_pruned(&slashed) || root.ignores(&path) {
        return Ok(0);
    }
    let project = projects.of(&path).map_err(Failure::Usage)?;
    if project.ignores(&path) {
        return Ok(0);
    }
    let file = Candidate { reported, path };
    let Some(source) = read_at(comparison.base_ref, &file, root.directory)? else {
        return Ok(0);
    };
    let names = FileNames {
        given: &file.reported,
        reported: &project.name_of(&file.path),
    };
    let violations = analyze_named(names, &source, &project.options).map_err(Failure::Analysis)?;
    Ok(SeverityCounts::of(&violations).score())
}

/// The additive score of every file a scan of the working directory covers, at the base and at
/// the head; `None` when the comparison names its own paths.
///
/// decision: the head total comes from one scan, and the base total from that and the changes:
/// head, minus the head score of each changed file, plus its base score, plus the base score of
/// each deleted file. A file that did not change scores the same on both sides, so no base
/// checkout is read in full.
/// decision: named paths give no total. The comparison then covers some files, and a file left
/// out that changed would make the base total wrong.
/// invariant: a changed file counts only when the scan covers it. A path the walk prunes
/// (`dist/`, `target/`) or an ignore pattern excludes is in neither total.
pub fn codebase_entropy(
    comparison: &Comparison,
    projects: &mut Projects,
    entries: &[DiffEntry],
) -> Result<Option<CodebaseEntropy>, Failure> {
    if !comparison.paths.is_empty() {
        return Ok(None);
    }
    let root = comparison.root;
    let directory = root.directory;
    let results = crate::scan_files(&[".".to_owned()], root, projects)?;
    let covered: BTreeSet<String> = results
        .iter()
        .map(|result| result.file_path.clone())
        .collect();
    let head: usize = results
        .iter()
        .map(|result| SeverityCounts::of(&result.violations).score())
        .sum();
    let mut base = head as i64;
    for entry in entries {
        if covered.contains(&paths::slash_separated(&entry.file_path)) {
            base += entry.base_score().unwrap_or(0) as i64 - entry.head_score as i64;
        }
    }
    for reported in deleted_files(comparison.base_ref, directory)? {
        base += deleted_base_score(comparison, projects, reported)? as i64;
    }
    Ok(Some(CodebaseEntropy {
        base: usize::try_from(base).unwrap_or(0),
        head,
        files: results.len(),
    }))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::{Command, Stdio};

    use esa_core::options::Options;
    use esa_core::report::diff::Comparison as Status;

    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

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
    fn repository(name: &str) -> Scratch {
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

    /// Each entry as its path and status. The path is spelled with `/`, so an expectation holds
    /// on every platform; a report spells it with the platform's separator.
    fn names(entries: Vec<(String, Status)>) -> Vec<String> {
        entries
            .into_iter()
            .map(|(file_path, status)| format!("{} {status:?}", paths::slash_separated(&file_path)))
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
    fn named_paths_replace_the_changed_files_and_are_reported_as_a_scan_reports_them() {
        let directory = repository("diff-named");
        let found = names(
            compared(
                &directory,
                "main",
                &["./worse.py", "added.py", "worse.py", "missing.py"],
                &[],
            )
            .unwrap(),
        );
        assert_eq!(found, ["added.py New", "worse.py Worsened(0)"]);
    }

    #[test]
    fn a_named_directory_or_wildcard_stands_for_its_supported_files() {
        let directory = repository_with_package("diff-named-directory");
        let whole = ["pkg/added.py New", "pkg/worse.py Worsened(0)"];
        assert_eq!(
            names(compared(&directory, "main", &["pkg"], &[]).unwrap()),
            whole
        );
        assert_eq!(
            names(compared(&directory, "main", &["pkg/*.py"], &[]).unwrap()),
            whole
        );
        assert_eq!(
            names(compared(&directory, "main", &["**/w*.py"], &[]).unwrap()),
            ["pkg/worse.py Worsened(0)"]
        );
    }

    #[test]
    fn a_changed_file_is_found_under_a_name_git_would_quote() {
        let directory = scratch_directory("diff-quoted-names");
        git(&directory, &["init", "-q", "-b", "main"]);
        for name in ["café.py", " lead.py", "two words.py"] {
            write(&directory.join(name), FLAT);
        }
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        for name in ["café.py", " lead.py", "two words.py"] {
            write(&directory.join(name), DEEP);
        }
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);

        let found = names(compared(&directory, "main", &[], &[]).unwrap());
        assert_eq!(
            found,
            [
                " lead.py Worsened(0)",
                "café.py Worsened(0)",
                "two words.py Worsened(0)"
            ]
        );
    }

    #[test]
    fn a_base_version_of_any_size_is_compared() {
        let directory = scratch_directory("diff-large-base");
        let large = format!("{FLAT}# {}\n", "x".repeat(1_100_000));
        assert!(large.len() > 1024 * 1024);
        git(&directory, &["init", "-q", "-b", "main"]);
        write(&directory.join("large.py"), &large);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        write(&directory.join("large.py"), DEEP);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);

        let found = names(compared(&directory, "main", &[], &[]).unwrap());
        assert_eq!(found, ["large.py Worsened(0)"]);
    }

    /// `repository` with a `pkg` directory holding the same kind of changes.
    fn repository_with_package(name: &str) -> Scratch {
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
        let repository = repository_with_package("diff-subdirectory");
        let package = repository.join("pkg");
        let found = names(compared(&package, "main", &[], &[]).unwrap());
        assert_eq!(found, ["added.py New", "worse.py Worsened(0)"]);
    }

    #[test]
    fn a_path_named_inside_a_subdirectory_is_read_at_the_base_from_there() {
        let repository = repository_with_package("diff-subdirectory-named");
        let package = repository.join("pkg");
        let found = names(compared(&package, "main", &["worse.py", "../top.py"], &[]).unwrap());
        assert_eq!(found, ["worse.py Worsened(0)", "../top.py Worsened(0)"]);
    }

    #[test]
    fn an_ignored_file_takes_no_part() {
        let directory = repository("diff-ignored");
        let found = names(compared(&directory, "main", &[], &["worse.py"]).unwrap());
        assert_eq!(found, ["added.py New", "better.py Improved(4)"]);
    }

    /// The problem a comparison fails with.
    fn failure(directory: &Path, base_ref: &str, paths: &[&str]) -> Failure {
        compared(directory, base_ref, paths, &[]).expect_err("expected a failed run")
    }

    #[test]
    fn an_unknown_base_ref_fails_the_run_with_and_without_named_paths() {
        let directory = repository("diff-unknown-ref");
        for paths in [&[][..], &["worse.py"][..]] {
            let Failure::Analysis(problem) = failure(&directory, "nosuch", paths) else {
                panic!("expected a failed analysis");
            };
            assert_eq!(
                problem,
                "cannot compare with nosuch: git finds no such commit from this directory"
            );
        }
    }

    #[test]
    fn a_directory_outside_a_repository_fails_the_run() {
        let directory = scratch_directory("diff-no-repository");
        write(&directory.join("a.py"), FLAT);
        // A repository above the scratch directory must not answer for it.
        let ceiling = directory.parent().unwrap().to_owned();
        let output = Command::new(GIT)
            .args(["rev-parse", "--git-dir"])
            .current_dir(&directory)
            .env("GIT_CEILING_DIRECTORIES", &ceiling)
            .output()
            .unwrap();
        if output.status.success() {
            return;
        }
        assert!(matches!(
            failure(&directory, "HEAD", &["a.py"]),
            Failure::Analysis(_)
        ));
    }

    #[test]
    fn a_base_ref_spelled_as_an_option_is_refused_before_git_runs() {
        let directory = repository("diff-option-ref");
        let Failure::Usage(problem) = failure(&directory, "-p", &["worse.py"]) else {
            panic!("expected a usage error");
        };
        assert_eq!(
            problem,
            "--base-ref must name a revision, not an option: -p"
        );
    }

    fn entropy_of(directory: &Path, paths: &[&str]) -> Option<CodebaseEntropy> {
        let paths: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
        let root = ScanRoot {
            directory,
            ignore_patterns: &[],
        };
        let mut projects = Projects::new(directory, Options::default(), None);
        let comparison = Comparison {
            base_ref: "main",
            paths: &paths,
            root: &root,
        };
        let entries = compare(&comparison, &mut projects).unwrap();
        codebase_entropy(&comparison, &mut projects, &entries).unwrap()
    }

    #[test]
    fn the_base_total_takes_back_a_change_and_adds_a_deleted_file_and_a_rename_is_neutral() {
        let directory = scratch_directory("diff-entropy");
        git(&directory, &["init", "-q", "-b", "main"]);
        for name in ["stays.py", "gone.py", "moved.py", "worse.py"] {
            write(&directory.join(name), DEEP);
        }
        write(&directory.join("worse.py"), FLAT);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        fs::remove_file(directory.join("gone.py")).unwrap();
        git(&directory, &["mv", "moved.py", "renamed.py"]);
        write(&directory.join("worse.py"), DEEP);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);

        let score = esa_core::report::SeverityCounts::of(
            &analyze_named(
                FileNames {
                    given: "a.py",
                    reported: "a.py",
                },
                DEEP.as_bytes(),
                &Options::default(),
            )
            .unwrap(),
        )
        .score();
        assert!(score > 0);

        // Base: stays, gone, moved and worse(FLAT = 0). Head: stays, renamed, worse(DEEP).
        let entropy = entropy_of(&directory, &[]).unwrap();
        assert_eq!(entropy.files, 3);
        assert_eq!(entropy.head, 3 * score);
        assert_eq!(entropy.base, 3 * score);
    }

    #[test]
    fn a_deleted_file_lowers_the_total_and_named_paths_give_none() {
        let directory = scratch_directory("diff-entropy-deleted");
        git(&directory, &["init", "-q", "-b", "main"]);
        write(&directory.join("stays.py"), DEEP);
        write(&directory.join("gone.py"), DEEP);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        fs::remove_file(directory.join("gone.py")).unwrap();
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);

        let entropy = entropy_of(&directory, &[]).unwrap();
        assert!(entropy.head > 0);
        assert_eq!(entropy.base, 2 * entropy.head);
        assert_eq!(entropy_of(&directory, &["stays.py"]), None);
    }

    #[test]
    fn a_run_inside_a_subdirectory_measures_only_that_subdirectory() {
        let directory = scratch_directory("diff-entropy-monorepo");
        git(&directory, &["init", "-q", "-b", "main"]);
        for name in ["a/x.py", "b/y.py", "b/gone.py"] {
            fs::create_dir_all(directory.join(name).parent().unwrap()).unwrap();
            write(&directory.join(name), DEEP);
        }
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "base"]);
        git(&directory, &["checkout", "-q", "-b", "feature"]);
        fs::remove_file(directory.join("b/gone.py")).unwrap();
        write(&directory.join("a/added.py"), FLAT);
        git(&directory, &["add", "-A"]);
        git(&directory, &["commit", "-q", "-m", "head"]);

        let whole = entropy_of(&directory, &[]).unwrap();
        let part_a = entropy_of(&directory.join("a"), &[]).unwrap();
        let part_b = entropy_of(&directory.join("b"), &[]).unwrap();

        // The deletion in `b` is not a change of `a`, and the file added in `a` is not one of `b`.
        assert_eq!((whole.files, part_a.files, part_b.files), (3, 2, 1));
        assert_eq!(part_a.base, part_a.head);
        assert_eq!(part_b.base, 2 * part_b.head);
        assert_eq!(whole.head, part_a.head + part_b.head);
    }
}
