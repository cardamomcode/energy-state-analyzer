//! # Hotspots
//!
//! Hotspots mode: how often each file changed in a window of history, which `git` supplies, to be
//! ranked with the files' scores (`esa_core::report::hotspots`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use esa_core::report::history::{
    Counting, FileChurn, ignored_revisions, log_arguments, names_window, read_history,
    window_arguments,
};
use esa_core::report::hotspots::{
    Window, changed_enough, hotspots, hotspots_report, render_hotspots_markdown,
};
use esa_core::report::render_json;

use crate::args::{DiffFormat, HotspotsRequest};
use crate::host::{self, GIT};
use crate::project::Projects;
use crate::scan::ScanRoot;
use crate::{Failure, scan_files};

/// The file that lists revisions that are not to be counted, as `git blame` reads it.
const IGNORE_REVISIONS: &str = ".git-blame-ignore-revs";
/// The entry that makes a directory the top of a repository: a directory, or a file in a submodule.
const REPOSITORY_ENTRY: &str = ".git";
/// What `git rev-parse` prints for a yes.
const YES: &str = "true";

/// Where the working directory is in its repository.
struct Checkout {
    /// The path from the repository's root to the working directory, ending in `/`; empty at
    /// the root.
    prefix: String,
    /// The repository's root.
    root: std::path::PathBuf,
}

/// Refuse a directory whose history cannot be read, and say where in the repository it is.
///
/// decision: a shallow clone is refused. A CI checkout of one commit has no history, and a
/// report built from it would say that nothing ever changes, which reads as good news.
fn checkout(directory: &Path) -> Result<Checkout, Failure> {
    let output = host::git_output(
        &[
            "rev-parse",
            "--is-inside-work-tree",
            "--is-shallow-repository",
            "--show-prefix",
        ],
        directory,
    )?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut lines = text.lines();
    if !output.success || lines.next() != Some(YES) {
        let _ = io::stderr().write_all(&output.stderr);
        return Err(Failure::Analysis(format!(
            "cannot read history: {GIT} finds no repository with a working tree from this directory"
        )));
    }
    if lines.next() == Some(YES) {
        return Err(Failure::Analysis(
            "cannot read history: this is a shallow clone; fetch the full history (in GitHub \
             Actions, `fetch-depth: 0` on actions/checkout)"
                .to_owned(),
        ));
    }
    let prefix = lines.next().unwrap_or("").to_owned();
    let depth = prefix.split('/').filter(|part| !part.is_empty()).count();
    let root = directory
        .ancestors()
        .nth(depth)
        .unwrap_or(directory)
        .to_path_buf();
    Ok(Checkout { prefix, root })
}

/// Refuse a `--since` value that names no window, and say how one is written.
///
/// decision: a clock this cannot read lets the value through, as an output of `git` it cannot
/// read does (`names_window`).
fn window_holds_history(since: &str, directory: &Path) -> Result<(), Failure> {
    let arguments = window_arguments(since);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let output = host::git_text(&arguments, directory)?;
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return Ok(());
    };
    if names_window(&String::from_utf8_lossy(&output), now.as_secs()) {
        return Ok(());
    }
    Err(Failure::Usage(format!(
        "--since={since} names no window: {GIT} read it as the present, not as a point in \
         history, such as 6.months or 2025-06-01"
    )))
}

/// The revisions the repository asks not to count, from `.git-blame-ignore-revs`.
///
/// decision: a missing or unreadable file is no ignored revisions. The file is a convenience
/// the project may not have.
fn ignored_in(root: &Path) -> BTreeSet<String> {
    ignored_revisions(&fs::read_to_string(root.join(IGNORE_REVISIONS)).unwrap_or_default())
}

/// Whether a repository nested below `root`, such as a submodule, holds a path under it.
///
/// decision: the `.git` entry is looked for and `git` is not asked, because with `GIT_DIR` set, as in
/// a hook, `git rev-parse --show-toplevel` names whichever directory it runs in.
fn in_nested_repository(path: &Path, root: &Path) -> bool {
    path.ancestors()
        .take_while(|ancestor| *ancestor != root)
        .any(|ancestor| ancestor.join(REPOSITORY_ENTRY).exists())
}

/// Refuse an input that is not in the repository whose history is read.
///
/// decision: history comes from the working directory's repository, so a file of another repository,
/// or of a nested one such as a submodule, would be ranked against commits that never touched it, and
/// the report would say that nothing changes. An input that does not exist is left to the scan, which
/// names it. A directory that holds a nested repository is let through: its other files are ranked.
fn inside_repository(inputs: &[String], directory: &Path) -> Result<(), Failure> {
    let checkout = checkout(directory)?;
    let root = checkout.root.canonicalize().unwrap_or(checkout.root);
    for input in inputs {
        let Ok(resolved) = directory.join(input).canonicalize() else {
            continue;
        };
        if !resolved.starts_with(&root) || in_nested_repository(&resolved, &root) {
            return Err(Failure::Usage(format!(
                "{input} is outside the repository whose history is read ({}); \
                 run --hotspots from inside the repository you want ranked",
                root.display()
            )));
        }
    }
    Ok(())
}

/// The hotspots report: the files of `inputs` ranked by how often they changed and how they score.
///
/// decision: with no path the report covers the working directory, as a ranking of the whole
/// codebase is what it is for.
/// invariant: the history is read before any file, so a directory without usable history fails
/// at once.
/// decision: only files with enough churn to be a hotspot are analyzed, so a large repository costs
/// what changed in it. A file left out this way is not read, so it cannot fail the run; the
/// configuration of its project still can.
pub fn report(
    request: &HotspotsRequest,
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
) -> Result<String, Failure> {
    inside_repository(inputs, root.directory)?;
    let (churn, window) = read(request, root.directory)?;
    let whole_directory = [".".to_owned()];
    let inputs = if inputs.is_empty() {
        &whole_directory[..]
    } else {
        inputs
    };
    let results = scan_files(inputs, root, projects, &|path| {
        changed_enough(&churn, path, request.min_commits)
    })?;
    let found = hotspots(&results, &churn, request.min_commits);
    Ok(match request.format {
        DiffFormat::Markdown => render_hotspots_markdown(&found, &window, request.limit),
        DiffFormat::Json => render_json(&hotspots_report(&found, &window, request.limit)),
    })
}

/// How often each file changed in the window, and the window itself.
fn read(
    request: &HotspotsRequest,
    directory: &Path,
) -> Result<(BTreeMap<String, FileChurn>, Window), Failure> {
    let checkout = checkout(directory)?;
    window_holds_history(&request.since, directory)?;
    let arguments = log_arguments(&request.since);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let output = host::git_text(&arguments, directory)?;
    let ignored = ignored_in(&checkout.root);
    let history = read_history(
        &String::from_utf8_lossy(&output),
        &Counting {
            prefix: &checkout.prefix,
            max_files_per_commit: request.max_files_per_commit,
            ignored: &ignored,
        },
    );
    Ok((
        history.files,
        Window {
            since: request.since.clone(),
            min_commits: request.min_commits,
            commits: history.commits,
            commits_skipped: history.commits_skipped,
        },
    ))
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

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

    fn request() -> HotspotsRequest {
        HotspotsRequest {
            since: "1.year".to_owned(),
            min_commits: 2,
            max_files_per_commit: 50,
            limit: esa_core::report::file_limit::FileLimit::DEFAULT,
            format: crate::args::DiffFormat::Json,
        }
    }

    fn commit(directory: &Scratch, (file, text): (&str, &str)) {
        fs::write(directory.join(file), text).unwrap();
        git(directory, &["add", "-A"]);
        git(directory, &["commit", "-q", "-m", "change"]);
    }

    #[test]
    fn history_is_read_from_a_repository_and_a_rename_is_followed() {
        let directory = scratch_directory("hotspots-history");
        git(&directory, &["init", "-q", "-b", "main"]);
        commit(&directory, ("old.py", "a = 1\n"));
        commit(&directory, ("old.py", "a = 2\n"));
        git(&directory, &["mv", "old.py", "new.py"]);
        git(&directory, &["commit", "-q", "-m", "rename"]);
        commit(&directory, ("new.py", "a = 3\n"));
        let (files, window) = read(&request(), &directory).unwrap();
        assert_eq!(files["new.py"].commits, 4);
        assert!(!files.contains_key("old.py"));
        assert_eq!((window.commits, window.commits_skipped), (4, 0));
    }

    #[test]
    fn a_file_above_the_working_directory_keeps_its_churn_under_the_name_a_scan_gives_it() {
        let directory = scratch_directory("hotspots-above");
        git(&directory, &["init", "-q", "-b", "main"]);
        fs::create_dir_all(directory.join("sub/deep")).unwrap();
        commit(&directory, ("sub/bad.py", "a = 1\n"));
        commit(&directory, ("sub/bad.py", "a = 2\n"));
        commit(&directory, ("sub/deep/worse.py", "b = 1\n"));
        let (files, _) = read(&request(), &directory.join("sub/deep")).unwrap();
        assert_eq!(files["../bad.py"].commits, 2);
        assert_eq!(files["worse.py"].commits, 1);
    }

    #[test]
    fn an_input_in_another_repository_is_refused_and_one_above_the_directory_is_not() {
        let repository = scratch_directory("hotspots-inside");
        git(&repository, &["init", "-q"]);
        fs::create_dir_all(repository.join("sub")).unwrap();
        let other = scratch_directory("hotspots-other");
        git(&other, &["init", "-q"]);
        fs::write(other.join("a.py"), "x = 1\n").unwrap();
        let inside = repository.join("sub");
        let elsewhere = other.join("a.py").to_string_lossy().into_owned();

        let problem = inside_repository(&[elsewhere], &inside).unwrap_err();
        assert!(
            matches!(&problem, Failure::Usage(text) if text.contains("outside the repository"))
        );
        assert!(inside_repository(&["..".to_owned(), "missing.py".to_owned()], &inside).is_ok());
    }

    #[test]
    fn an_input_in_a_nested_repository_is_refused() {
        let outer = scratch_directory("hotspots-outer");
        git(&outer, &["init", "-q"]);
        let nested = outer.join("vendor/lib");
        fs::create_dir_all(&nested).unwrap();
        git(&nested, &["init", "-q"]);
        fs::write(nested.join("a.py"), "x = 1\n").unwrap();

        let problem = inside_repository(&["vendor/lib/a.py".to_owned()], &outer).unwrap_err();
        assert!(
            matches!(&problem, Failure::Usage(text) if text.contains("outside the repository"))
        );
        fs::create_dir_all(outer.join("sub")).unwrap();
        let ordinary = [".".to_owned(), "sub".to_owned()];
        assert!(inside_repository(&ordinary, &outer).is_ok());
    }

    #[test]
    fn a_window_git_reads_as_the_present_is_refused_rather_than_reported_as_empty() {
        let directory = scratch_directory("hotspots-window");
        git(&directory, &["init", "-q", "-b", "main"]);
        commit(&directory, ("a.py", "a = 1\n"));
        let empty = HotspotsRequest {
            since: "not-a-date".to_owned(),
            ..request()
        };
        let problem = read(&empty, &directory).unwrap_err();
        assert!(
            matches!(&problem, Failure::Usage(said) if said.contains("names no window")),
            "{problem:?}"
        );
        assert!(read(&request(), &directory).is_ok());
    }
}
