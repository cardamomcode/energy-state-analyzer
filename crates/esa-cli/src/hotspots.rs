//! # Hotspots
//!
//! Hotspots mode: how often each file changed in a window of history, which `git` supplies, to be
//! ranked with the files' scores (`esa_core::report::hotspots`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use esa_core::report::hotspots::{
    FileChurn, Window, hotspots, hotspots_report, render_hotspots_markdown,
};
use esa_core::report::render_json;

use crate::args::{DiffFormat, HotspotsRequest};
use crate::host::{self, GIT};
use crate::project::Projects;
use crate::scan::ScanRoot;
use crate::{Failure, scan_files};

/// What separates the parts of `git log -z` output.
const NUL: char = '\0';
/// What opens a commit in the log: the first byte of the format below.
const COMMIT_MARK: char = '\u{1}';
/// The file that lists revisions that are not to be counted, as `git blame` reads it.
const IGNORE_REVISIONS: &str = ".git-blame-ignore-revs";
/// What `git rev-parse` prints for a yes.
const YES: &str = "true";
/// The parts of a change in the log: lines added, lines deleted, and the path.
const CHANGE_PARTS: usize = 3;
/// The length of a full object name.
const OBJECT_NAME_LENGTH: usize = 40;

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
fn ignored_revisions(root: &Path) -> BTreeSet<String> {
    fs::read_to_string(root.join(IGNORE_REVISIONS))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split('#').next()?.split_whitespace().next())
        .filter(|name| {
            name.len() == OBJECT_NAME_LENGTH && name.chars().all(|c| c.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
        .collect()
}

/// One file's change in one commit, as `git log --numstat -z` gives it.
struct Change {
    /// The path after the commit.
    path: String,
    /// The path before it, when the commit renamed the file.
    renamed_from: Option<String>,
    lines: usize,
}

/// A commit with what it changed.
struct Commit {
    hash: String,
    changes: Vec<Change>,
}

/// The commits of `git log --numstat -z --format=%x01%H`, newest first.
///
/// invariant: a commit starts at the token that opens with the mark, and its changes are the
/// tokens up to the next. A change is `added TAB deleted TAB path`, and a rename is
/// `added TAB deleted TAB` followed by the old and the new path as two tokens of their own. A
/// binary file has no counts and counts as no lines.
fn parse_log(output: &str) -> Vec<Commit> {
    let mut commits: Vec<Commit> = Vec::new();
    let mut tokens = output.split(NUL);
    while let Some(token) = tokens.next() {
        if let Some(hash) = token.strip_prefix(COMMIT_MARK) {
            commits.push(Commit {
                hash: hash.to_ascii_lowercase(),
                changes: Vec::new(),
            });
        } else if let (Some(change), Some(commit)) =
            (change_of(token, &mut tokens), commits.last_mut())
        {
            commit.changes.push(change);
        }
    }
    commits
}

/// The change a token starts, taking the two paths of a rename from `rest`; `None` for a token
/// that is no change.
fn change_of<'a>(token: &str, rest: &mut impl Iterator<Item = &'a str>) -> Option<Change> {
    let mut parts = token.trim_start_matches('\n').splitn(CHANGE_PARTS, '\t');
    let (added, deleted, path) = (parts.next()?, parts.next()?, parts.next()?);
    let lines = added.parse::<usize>().unwrap_or(0) + deleted.parse::<usize>().unwrap_or(0);
    if !path.is_empty() {
        return Some(Change {
            path: path.to_owned(),
            renamed_from: None,
            lines,
        });
    }
    let (old, new) = (rest.next()?, rest.next()?);
    Some(Change {
        path: new.to_owned(),
        renamed_from: Some(old.to_owned()),
        lines,
    })
}

/// How often each file changed, under the path it has now.
///
/// invariant: the commits are newest first, so a rename seen on the way down tells what the
/// older commits' name for the file is today. A commit that changes more than
/// `max_files_per_commit` files, or is named in `ignored`, is not counted at all.
/// invariant: `prefix` is the path from the repository's root to the directory the report is
/// from. A path outside it is dropped, and the others lose the prefix, so they are named as a
/// scan names them. The files of a commit are counted before this, so a bulk change is one
/// wherever it landed.
fn churn(
    commits: &[Commit],
    prefix: &str,
    max_files_per_commit: usize,
    ignored: &BTreeSet<String>,
) -> (BTreeMap<String, FileChurn>, usize, usize) {
    let mut names = Names::default();
    let mut files: BTreeMap<String, FileChurn> = BTreeMap::new();
    let (mut counted, mut skipped) = (0, 0);
    for commit in commits.iter().filter(|commit| !commit.changes.is_empty()) {
        // A rename is followed even in a commit that is not counted: the name changed anyway.
        names.follow_renames(commit);
        if commit.changes.len() > max_files_per_commit || ignored.contains(&commit.hash) {
            skipped += 1;
        } else {
            counted += 1;
            count(commit, &names, prefix, &mut files);
        }
    }
    (files, counted, skipped)
}

/// What each path that was renamed since is called today.
#[derive(Default)]
struct Names<'a>(BTreeMap<&'a str, &'a str>);

impl<'a> Names<'a> {
    fn of(&self, path: &'a str) -> &'a str {
        self.0.get(path).copied().unwrap_or(path)
    }

    fn follow_renames(&mut self, commit: &'a Commit) {
        for change in &commit.changes {
            if let Some(old) = &change.renamed_from {
                self.0.insert(old, self.of(&change.path));
            }
        }
    }
}

/// Add the changes of one commit to the files' churn, under their names from the directory.
fn count(commit: &Commit, names: &Names, prefix: &str, files: &mut BTreeMap<String, FileChurn>) {
    for change in &commit.changes {
        let Some(local) = names.of(&change.path).strip_prefix(prefix) else {
            continue;
        };
        let entry = files.entry(local.to_owned()).or_default();
        entry.commits += 1;
        entry.lines_changed += change.lines;
    }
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
    // The value is joined to the option, so a value that starts with `-` is not read as one.
    let since = format!("--since={}", request.since);
    let output = git_text(
        &[
            "log",
            &since,
            "--no-merges",
            "-M",
            "--numstat",
            "-z",
            "--format=%x01%H",
        ],
        directory,
    )?;
    let commits = parse_log(&String::from_utf8_lossy(&output));
    let ignored = ignored_revisions(&checkout.root);
    let (files, counted, skipped) = churn(
        &commits,
        &checkout.prefix,
        request.max_files_per_commit,
        &ignored,
    );
    Ok((
        files,
        Window {
            since: request.since.clone(),
            min_commits: request.min_commits,
            commits: counted,
            commits_skipped: skipped,
        },
    ))
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

    fn log(parts: &[&str]) -> String {
        parts.join("\0")
    }

    fn files_of(output: &str) -> BTreeMap<String, FileChurn> {
        churn(&parse_log(output), "", 50, &BTreeSet::new()).0
    }

    #[test]
    fn a_log_is_read_into_commits_with_their_changes_newest_first() {
        let output = log(&[
            "\u{1}bb",
            "\n3\t1\ta.py",
            "-\t-\timage.png",
            "\u{1}aa",
            "\n10\t0\ta.py",
            "",
        ]);
        let commits = parse_log(&output);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].hash, "bb");
        assert_eq!(
            commits[0]
                .changes
                .iter()
                .map(|c| (c.path.as_str(), c.lines))
                .collect::<Vec<_>>(),
            [("a.py", 4), ("image.png", 0)]
        );
    }

    #[test]
    fn a_rename_gives_older_commits_the_new_name() {
        let output = log(&[
            "\u{1}cc",
            "\n1\t1\ta.py",
            "\u{1}bb",
            "\n0\t0\t",
            "old.py",
            "a.py",
            "\u{1}aa",
            "\n5\t0\told.py",
            "",
        ]);
        let files = files_of(&output);
        assert_eq!(files.len(), 1);
        assert_eq!(
            files["a.py"],
            FileChurn {
                commits: 3,
                lines_changed: 7
            }
        );
    }

    #[test]
    fn a_bulk_commit_is_not_counted_and_is_reported_as_skipped() {
        let output = log(&[
            "\u{1}bb",
            "\n1\t1\ta.py",
            "1\t1\tb.py",
            "\u{1}aa",
            "\n1\t1\ta.py",
            "",
        ]);
        let (files, counted, skipped) = churn(&parse_log(&output), "", 1, &BTreeSet::new());
        assert_eq!((counted, skipped), (1, 1));
        assert_eq!(files["a.py"].commits, 1);
        assert!(!files.contains_key("b.py"));
    }

    #[test]
    fn an_ignored_revision_is_not_counted() {
        let output = log(&["\u{1}bb", "\n1\t1\ta.py", ""]);
        let ignored = BTreeSet::from(["bb".to_owned()]);
        let (files, counted, skipped) = churn(&parse_log(&output), "", 50, &ignored);
        assert!(files.is_empty());
        assert_eq!((counted, skipped), (0, 1));
    }

    #[test]
    fn paths_are_named_from_the_directory_and_those_outside_it_are_dropped() {
        let output = log(&["\u{1}bb", "\n1\t1\tsub/a.py", "1\t1\tother/b.py", ""]);
        let (files, ..) = churn(&parse_log(&output), "sub/", 50, &BTreeSet::new());
        assert_eq!(files.keys().collect::<Vec<_>>(), ["a.py"]);
    }

    #[test]
    fn the_ignore_file_lists_full_names_and_comments_are_dropped() {
        let directory = scratch_directory("hotspots-ignore");
        let name = "ABCDEF0123456789abcdef0123456789abcdef01";
        fs::write(
            directory.join(IGNORE_REVISIONS),
            format!("# format everything\n{name} # fmt\nnot-a-revision\n"),
        )
        .unwrap();
        assert_eq!(
            ignored_revisions(&directory),
            BTreeSet::from([name.to_ascii_lowercase()])
        );
    }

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
