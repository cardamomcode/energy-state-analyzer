//! # Hotspots
//!
//! Hotspots mode: how often each file changed in a window of history, which `git` supplies, to be
//! ranked with the files' scores (`esa_core::report::hotspots`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use esa_core::report::history::{
    Counting, FileChurn, ignored_revisions, log_arguments, read_history,
};
use esa_core::report::hotspots::{Window, hotspots, hotspots_report, render_hotspots_markdown};
use esa_core::report::render_json;

use crate::args::{DiffFormat, HotspotsRequest};
use crate::host::{self, GIT};
use crate::project::Projects;
use crate::scan::ScanRoot;
use crate::{Failure, scan_files};

/// The file that lists revisions that are not to be counted, as `git blame` reads it.
const IGNORE_REVISIONS: &str = ".git-blame-ignore-revs";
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

/// Run `git`, or say that it could not be started.
fn run_git(arguments: &[&str], directory: &Path) -> Result<host::GitOutput, Failure> {
    host::git(arguments, directory)
        .map_err(|error| Failure::Analysis(format!("could not run {GIT}: {error}")))
}

/// Run `git` and return its standard output, or fail with what it said.
fn git_text(arguments: &[&str], directory: &Path) -> Result<Vec<u8>, Failure> {
    let output = run_git(arguments, directory)?;
    if output.success {
        return Ok(output.stdout);
    }
    // Passing on what git said is best effort; the failure below is reported either way.
    let _ = io::stderr().write_all(&output.stderr);
    Err(Failure::Analysis(format!(
        "Error: Command failed: {GIT} {}\n{}",
        arguments.join(" "),
        String::from_utf8_lossy(&output.stderr)
    )))
}

/// Refuse a directory whose history cannot be read, and say where in the repository it is.
///
/// decision: a shallow clone is refused. A CI checkout of one commit has no history, and a
/// report built from it would say that nothing ever changes, which reads as good news.
fn checkout(directory: &Path) -> Result<Checkout, Failure> {
    let output = run_git(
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

/// The revisions the repository asks not to count, from `.git-blame-ignore-revs`.
///
/// decision: a missing or unreadable file is no ignored revisions. The file is a convenience
/// the project may not have.
fn ignored_in(root: &Path) -> BTreeSet<String> {
    ignored_revisions(&fs::read_to_string(root.join(IGNORE_REVISIONS)).unwrap_or_default())
}

/// The hotspots report: the files of `inputs` ranked by how often they changed and how they score.
///
/// decision: with no path the report covers the working directory, as a ranking of the whole
/// codebase is what it is for.
/// invariant: the history is read before any file, so a directory without usable history fails
/// at once.
pub fn report(
    request: &HotspotsRequest,
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
) -> Result<String, Failure> {
    let (churn, window) = read(request, root.directory)?;
    let whole_directory = [".".to_owned()];
    let inputs = if inputs.is_empty() {
        &whole_directory[..]
    } else {
        inputs
    };
    let results = scan_files(inputs, root, projects)?;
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
    let arguments = log_arguments(&request.since);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let output = git_text(&arguments, directory)?;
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
}
