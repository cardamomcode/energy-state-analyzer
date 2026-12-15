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
/// The length of a full object name.
const OBJECT_NAME_LENGTH: usize = 40;

/// The arguments to `git` that print the log this module reads, for the commits since `since`.
///
/// invariant: the value is joined to the option, so a value that starts with `-` is not read
/// as an option by `git`.
pub fn log_arguments(since: &str) -> Vec<String> {
    [
        "log".to_owned(),
        format!("--since={since}"),
        "--no-merges".to_owned(),
        "-M".to_owned(),
        "--numstat".to_owned(),
        "-z".to_owned(),
        "--format=%x01%H".to_owned(),
    ]
    .into()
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
    /// empty at the root.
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
            name.len() == OBJECT_NAME_LENGTH && name.chars().all(|c| c.is_ascii_hexdigit())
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
/// from. A path outside it is dropped, and the others lose the prefix, so they are named as a
/// scan names them. The files of a commit are counted before this, so a bulk change is one
/// wherever it landed.
fn churn(commits: &[Commit], counting: &Counting) -> History {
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
            count(commit, &names, counting.prefix, &mut history.files);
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
    fn the_log_arguments_join_the_window_to_its_option() {
        let arguments = log_arguments("-1.day");
        assert_eq!(arguments[0], "log");
        assert_eq!(arguments[1], "--since=-1.day");
        assert!(arguments.contains(&"--numstat".to_owned()));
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
    fn paths_are_named_from_the_directory_and_those_outside_it_are_dropped() {
        let output = log(&["\u{1}bb", "\n1\t1\tsub/a.py", "1\t1\tother/b.py", ""]);
        let ignored = BTreeSet::new();
        let counting = Counting {
            prefix: "sub/",
            ..counting(&ignored)
        };
        let history = read_history(&output, &counting);
        assert_eq!(history.files.keys().collect::<Vec<_>>(), ["a.py"]);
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
}
