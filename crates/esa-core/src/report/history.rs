//! # History
//!
//! How often each file changed in a window of git history. Pure: the caller runs `git` with
//! `log_arguments` and hands the output here, so the command line and the editor read a history
//! the same way.

use std::collections::{BTreeMap, BTreeSet};

/// What separates the parts of `git log -z` output.
const NUL: char = '\0';
/// What opens a commit in the log: the first byte of the format in `log_arguments`.
const COMMIT_MARK: char = '\u{1}';
/// The parts of a change in the log: lines added, lines deleted, and the path.
const CHANGE_PARTS: usize = 3;
/// The lengths a full object name has: SHA-1 and SHA-256. A repository built either way lists
/// the revisions it ignores by full name, so both are read.
const OBJECT_NAME_LENGTHS: [usize; 2] = [40, 64];
/// What separates the parts of a path in a repository.
const SLASH: &str = "/";
/// What names the directory above one, in a path from the directory the report is from.
const PARENT: &str = "..";

/// The arguments to `git` that print the log this module reads, for the commits since `since`.
///
/// invariant: the value is joined to the option, so a value that starts with `-` is not read
/// as an option by `git`.
/// invariant: `--topo-order` is what lets a rename be followed. By commit date, `git log` can
/// print a commit before a rename made by one of its descendants, when the two branches' clocks
/// disagree; the churn of that commit would then stay under a name no file has today and be
/// dropped. Topological order shows no commit before any of its descendants. A change
/// concurrent with the rename, neither one an ancestor of the other, has no such order and
/// stays under the old name.
pub fn log_arguments(since: &str) -> Vec<String> {
    [
        "log".to_owned(),
        format!("--since={since}"),
        "--no-merges".to_owned(),
        "--topo-order".to_owned(),
        "-M".to_owned(),
        "--numstat".to_owned(),
        "-z".to_owned(),
        "--format=%x01%H".to_owned(),
    ]
    .into()
}

/// What `git rev-parse --since` prints before the point in time it read the value as.
const MAX_AGE: &str = "--max-age=";

/// The arguments to `git` that print how it reads `since`, for `names_window`.
pub fn window_arguments(since: &str) -> Vec<String> {
    ["rev-parse".to_owned(), format!("--since={since}")].into()
}

/// Whether the output of `window_arguments` shows a point in history, at `now` in seconds since
/// the Unix epoch.
///
/// decision: `git` refuses no `--since` value: what it cannot read as a point in history it
/// reads as the present, which leaves a window with nothing in it. A ranking of nothing reads
/// as good news, as a shallow clone's would, so a window that cannot hold a commit is refused
/// rather than reported on.
/// decision: an output this cannot read lets the value through. The check exists to catch a
/// misspelled window, not to stand between the reader and a report.
pub fn names_window(output: &str, now: u64) -> bool {
    output
        .lines()
        .find_map(|line| line.strip_prefix(MAX_AGE)?.parse::<u64>().ok())
        .is_none_or(|start| start < now)
}

/// How often one file changed in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FileChurn {
    pub commits: usize,
    pub lines_changed: usize,
}

/// What a history gave: the churn of each file, and how many commits were counted and skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct History {
    pub files: BTreeMap<String, FileChurn>,
    pub commits: usize,
    pub commits_skipped: usize,
}

/// How a history is counted.
#[derive(Debug, Clone, Copy)]
pub struct Counting<'a> {
    /// The path from the repository's root to the directory the report is from, ending in `/`;
    /// empty at the root. Every path is named from there.
    pub prefix: &'a str,
    /// A commit that changes more files than this is a bulk change and is not counted.
    pub max_files_per_commit: usize,
    /// Revisions that are not counted, as full lowercase names.
    pub ignored: &'a BTreeSet<String>,
}

/// The revisions a `.git-blame-ignore-revs` file lists: full object names, with comments and
/// anything else dropped.
pub fn ignored_revisions(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.split('#').next()?.split_whitespace().next())
        .filter(|name| {
            OBJECT_NAME_LENGTHS.contains(&name.len()) && name.chars().all(|c| c.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
        .collect()
}

/// How often each file changed in the log `git` printed for `log_arguments`.
pub fn read_history(log: &str, counting: &Counting) -> History {
    churn(&parse_log(log), counting)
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
/// `counting.max_files_per_commit` files, or is named in `counting.ignored`, is not counted at all.
/// invariant: `counting.prefix` is the path from the repository's root to the directory the report is
/// from, and every path is named from there, as a scan names it: a path outside that directory
/// leads up to it rather than being dropped, so a scan given a path above its directory finds
/// the churn of the files it reports. The files of a commit are counted before this, so a bulk
/// change is one wherever it landed.
fn churn(commits: &[Commit], counting: &Counting) -> History {
    let directory = directory_parts(counting.prefix);
    let mut names = Names::default();
    let mut history = History::default();
    for commit in commits.iter().filter(|commit| !commit.changes.is_empty()) {
        // A rename is followed even in a commit that is not counted: the name changed anyway.
        names.follow_renames(commit);
        if commit.changes.len() > counting.max_files_per_commit
            || counting.ignored.contains(&commit.hash)
        {
            history.commits_skipped += 1;
        } else {
            history.commits += 1;
            count(commit, &names, &directory, &mut history.files);
        }
    }
    history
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

/// The names of the directories a prefix leads through, from the repository's root.
fn directory_parts(prefix: &str) -> Vec<&str> {
    prefix
        .split(SLASH)
        .filter(|part| !part.is_empty())
        .collect()
}

/// A repository path as the directory the report is from names it: `..` for each step from that
/// directory up to the one the two share, then the path down from there.
fn from_directory(path: &str, directory: &[&str]) -> String {
    if directory.is_empty() {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split(SLASH).collect();
    let shared = directory
        .iter()
        .zip(&parts)
        .take_while(|(mine, theirs)| mine == theirs)
        .count();
    directory[shared..]
        .iter()
        .map(|_| PARENT)
        .chain(parts[shared..].iter().copied())
        .collect::<Vec<_>>()
        .join(SLASH)
}

/// Add the changes of one commit to the files' churn, under their names from the directory.
fn count(
    commit: &Commit,
    names: &Names,
    directory: &[&str],
    files: &mut BTreeMap<String, FileChurn>,
) {
    for change in &commit.changes {
        let entry = files
            .entry(from_directory(names.of(&change.path), directory))
            .or_default();
        entry.commits += 1;
        entry.lines_changed += change.lines;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(parts: &[&str]) -> String {
        parts.join("\0")
    }

    fn counting(ignored: &BTreeSet<String>) -> Counting<'_> {
        Counting {
            prefix: "",
            max_files_per_commit: 50,
            ignored,
        }
    }

    #[test]
    fn the_log_arguments_join_the_window_to_its_option_and_order_the_log_for_renames() {
        let arguments = log_arguments("-1.day");
        assert_eq!(arguments[0], "log");
        assert_eq!(arguments[1], "--since=-1.day");
        assert!(arguments.contains(&"--numstat".to_owned()));
        assert!(arguments.contains(&"--topo-order".to_owned()));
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
        let history = read_history(&output, &counting(&BTreeSet::new()));
        assert_eq!(history.files.len(), 1);
        assert_eq!(
            history.files["a.py"],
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
        let ignored = BTreeSet::new();
        let counting = Counting {
            max_files_per_commit: 1,
            ..counting(&ignored)
        };
        let history = read_history(&output, &counting);
        assert_eq!((history.commits, history.commits_skipped), (1, 1));
        assert_eq!(history.files["a.py"].commits, 1);
        assert!(!history.files.contains_key("b.py"));
    }

    #[test]
    fn an_ignored_revision_is_not_counted() {
        let output = log(&["\u{1}bb", "\n1\t1\ta.py", ""]);
        let ignored = BTreeSet::from(["bb".to_owned()]);
        let history = read_history(&output, &counting(&ignored));
        assert!(history.files.is_empty());
        assert_eq!((history.commits, history.commits_skipped), (0, 1));
    }

    #[test]
    fn paths_are_named_from_the_directory_and_those_outside_it_lead_up_to_it() {
        let output = log(&["\u{1}bb", "\n1\t1\tsub/a.py", "1\t1\tother/b.py", ""]);
        let ignored = BTreeSet::new();
        let counting = Counting {
            prefix: "sub/",
            ..counting(&ignored)
        };
        let history = read_history(&output, &counting);
        assert_eq!(
            history.files.keys().collect::<Vec<_>>(),
            ["../other/b.py", "a.py"]
        );
    }

    #[test]
    fn a_path_beside_the_directory_is_named_with_the_steps_up_to_it() {
        let output = log(&[
            "\u{1}bb",
            "\n1\t1\tsub/bad.py",
            "1\t1\tsub/deep/worse.py",
            "",
        ]);
        let ignored = BTreeSet::new();
        let counting = Counting {
            prefix: "sub/deep/",
            ..counting(&ignored)
        };
        let history = read_history(&output, &counting);
        assert_eq!(
            history.files.keys().collect::<Vec<_>>(),
            ["../bad.py", "worse.py"]
        );
    }

    #[test]
    fn the_ignore_file_lists_full_names_and_comments_are_dropped() {
        let name = "ABCDEF0123456789abcdef0123456789abcdef01";
        let text = format!("# format everything\n{name} # fmt\nnot-a-revision\n");
        assert_eq!(
            ignored_revisions(&text),
            BTreeSet::from([name.to_ascii_lowercase()])
        );
    }

    #[test]
    fn a_full_name_is_read_whether_the_repository_hashes_with_sha_1_or_sha_256() {
        let sha256 = "a".repeat(64);
        let text = format!("{sha256}\n{}\n{}\n", "b".repeat(40), "c".repeat(50));
        assert_eq!(
            ignored_revisions(&text),
            BTreeSet::from([sha256, "b".repeat(40)])
        );
    }
}
