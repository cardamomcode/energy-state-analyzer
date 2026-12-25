//! # Scan
//!
//! Expanding the paths given on the command line into the set of source files to analyze: every
//! supported file under a directory, minus dependency and build directories and whatever
//! `.esaignore` excludes.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use esa_core::Grammar;

use crate::NAME;
use crate::ignore::{NamePattern, WILDCARD, is_ignored};
use crate::paths::{components, relative, resolve, slash_separated};

/// Directory names never walked into: dependencies, build output, caches, and environments.
///
/// invariant: an entry with one of these names is skipped whether it is a directory or a file, and
/// only while walking — a directory named on the command line is scanned whatever its name.
const PRUNED_NAMES: [&str; 25] = [
    "node_modules",
    ".git",
    "bin",
    "obj",
    "dist",
    "out",
    "build",
    "fable-out",
    "fable_modules",
    "fable-tests",
    "spike-js",
    ".next",
    "coverage",
    ".vscode-test",
    "target",
    ".gradle",
    "__pycache__",
    ".venv",
    "venv",
    ".tox",
    ".nox",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".worktrees",
];

/// Whether a walk skips a path, because a component of it is a dependency, build, or cache
/// directory. `path` is relative and spelled with `/`.
pub fn is_pruned(path: &str) -> bool {
    path.split('/').any(|name| PRUNED_NAMES.contains(&name))
}

/// A separator accepted in a wildcard on every platform.
const CURRENT_DIRECTORY: &str = ".";

/// The component that stands for any number of directories, none included.
const ANY_DEPTH: &str = "**";

/// The part of a wildcard input that holds its wildcards, as lowercase components.
///
/// - `*` stands for any run of characters inside one file or directory name
/// - `**` as a whole component stands for any number of directories, including none
///
/// decision: this is the whole language. There is no `?`, no character class, no brace
/// expansion, and no negation; an input that needs them names its files or directories.
/// decision: letter case is ignored, as it is when a file's suffix selects its grammar, so
/// `**/*.py` names `MAIN.PY` too.
struct Glob {
    components: Vec<String>,
}

impl Glob {
    fn new(components: &[&str]) -> Glob {
        Glob {
            components: components
                .iter()
                .map(|component| component.to_lowercase())
                .collect(),
        }
    }

    /// Whether a slash-separated path, relative to the directory the glob is applied in,
    /// matches from its first component to its last.
    fn matches(&self, path: &str) -> bool {
        let names: Vec<String> = components(path)
            .into_iter()
            .map(str::to_lowercase)
            .collect();
        matches_from(&self.components, &names)
    }
}

/// Whether the names match the pattern components, each consumed in order.
fn matches_from(components: &[String], names: &[String]) -> bool {
    match components {
        [] => names.is_empty(),
        [any, rest @ ..] if any == ANY_DEPTH => {
            (0..=names.len()).any(|skipped| matches_from(rest, &names[skipped..]))
        }
        [component, rest @ ..] => match names {
            [name, later @ ..] => NamePattern(component).matches(name) && matches_from(rest, later),
            [] => false,
        },
    }
}

/// Whether an input is a wildcard pattern and not the name of a file or directory.
pub fn is_wildcard(input: &str) -> bool {
    input.contains(WILDCARD)
}

/// Where a scan runs and what it leaves out.
pub struct ScanRoot<'a> {
    /// The absolute directory that relative inputs and ignore patterns are resolved against.
    pub directory: &'a Path,
    pub ignore_patterns: &'a [String],
}

impl ScanRoot<'_> {
    /// Whether the ignore patterns exclude an absolute path.
    pub fn ignores(&self, path: &Path) -> bool {
        let relative = slash_separated(&relative(self.directory, path));
        is_ignored(&relative, self.ignore_patterns)
    }

    /// Every supported file beneath `directory`, in no particular order.
    ///
    /// invariant: symbolic links are neither followed nor collected, so a link cycle cannot make
    /// the walk endless.
    /// invariant: a directory that cannot be read fails the walk, and the failure names it by
    /// its path from the scan's directory. A scan that left it out would report fewer files
    /// without saying so.
    fn walk(&self, directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
        let unreadable = |error: io::Error| {
            let shown = match relative(self.directory, directory) {
                shown if shown.is_empty() => CURRENT_DIRECTORY.to_owned(),
                shown => shown,
            };
            format!("Could not read directory {shown}: {error}")
        };
        for entry in fs::read_dir(directory).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let (path, kind) = (entry.path(), entry.file_type().map_err(unreadable)?);
            let name = entry.file_name().to_string_lossy().into_owned();
            if PRUNED_NAMES.contains(&name.as_str()) || self.ignores(&path) {
                continue;
            }
            if kind.is_dir() {
                self.walk(&path, files)?;
            } else if kind.is_file() && Grammar::for_file_name(&name).is_some() {
                files.push(path);
            }
        }
        Ok(())
    }

    /// The supported files a wildcard input names.
    ///
    /// The pattern is split into components. Those in front of the first one with a `*` name a
    /// directory, which is walked; a file beneath it is kept when the rest of its path matches
    /// the rest of the pattern (`Glob`).
    ///
    /// invariant: a component ends at `/` or the platform's separator, so on Windows a pattern
    /// may be spelled either way: `src/**/*.py` and `src\**\*.py` name the same files.
    /// invariant: a directory that does not exist, or that the ignore patterns exclude, yields
    /// nothing. What the walk prunes (`node_modules`, `target`) is not matched either.
    fn expand_wildcard(&self, pattern: &str, files: &mut Vec<PathBuf>) -> Result<(), String> {
        let components = components(pattern);
        let literal = components
            .iter()
            .position(|component| is_wildcard(component))
            .unwrap_or(components.len());
        let directory = match literal {
            0 => CURRENT_DIRECTORY.to_owned(),
            count => components[..count].join(MAIN_SEPARATOR_STR),
        };
        let path = resolve(self.directory, &directory);
        let is_directory = fs::metadata(&path).is_ok_and(|found| found.is_dir());
        if !is_directory || self.ignores(&path) {
            return Ok(());
        }
        let glob = Glob::new(&components[literal..]);
        let mut beneath = Vec::new();
        self.walk(&path, &mut beneath)?;
        files.extend(
            beneath
                .into_iter()
                .filter(|file| glob.matches(&slash_separated(&relative(&path, file)))),
        );
        Ok(())
    }

    /// The supported files an input names: the file itself, everything beneath a directory, or
    /// what a wildcard matches. An input that does not exist, is unsupported, or is ignored
    /// contributes nothing.
    ///
    /// decision: a file or directory that is named and that the ignore patterns exclude is left
    /// out with a note on standard error. The run goes on, because a caller that passes every
    /// changed file relies on the patterns to drop some; the note is there because a run that
    /// names one file and reports `filesScanned: 0` otherwise looks like a clean file.
    fn expand(&self, input: &str, files: &mut Vec<PathBuf>) -> Result<(), String> {
        if is_wildcard(input) {
            return self.expand_wildcard(input, files);
        }
        let path = resolve(self.directory, input);
        let Ok(metadata) = fs::metadata(&path) else {
            return Ok(());
        };
        if self.ignores(&path) {
            eprintln!(
                "{NAME}: {input} is excluded by {} and is not analyzed",
                crate::ignore::FILE_NAME
            );
            Ok(())
        } else if metadata.is_dir() {
            self.walk(&path, files)
        } else {
            if metadata.is_file() && Grammar::for_file_name(input).is_some() {
                files.push(path);
            }
            Ok(())
        }
    }
}

/// The distinct supported files the inputs name, as absolute paths in report order.
///
/// invariant: the order is by path text compared as UTF-16 code units, the order the reference
/// sorts in; a report lists files in this order.
pub fn supported_files(inputs: &[String], root: &ScanRoot) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for input in inputs {
        root.expand(input, &mut files)?;
    }
    files.sort_by(|left, right| utf16_order(left, right));
    files.dedup();
    Ok(files)
}

fn utf16_order(left: &Path, right: &Path) -> Ordering {
    let (left, right) = (left.to_string_lossy(), right.to_string_lossy());
    left.encode_utf16().cmp(right.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

    /// A fresh directory under the build's temporary directory holding the given files.
    fn tree(name: &str, files: &[&str]) -> Scratch {
        let directory = scratch_directory(name);
        for file in files {
            let path = directory.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        directory
    }

    fn scan(directory: &Path, inputs: &[&str], patterns: &[&str]) -> Vec<String> {
        let patterns: Vec<String> = patterns.iter().map(|pattern| pattern.to_string()).collect();
        let inputs: Vec<String> = inputs.iter().map(|input| input.to_string()).collect();
        let root = ScanRoot {
            directory,
            ignore_patterns: &patterns,
        };
        supported_files(&inputs, &root)
            .unwrap()
            .iter()
            .map(|file| slash_separated(&relative(directory, file)))
            .collect()
    }

    /// A wildcard written with `/`, spelled with the platform's separator.
    fn native(pattern: &str) -> String {
        pattern.replace('/', std::path::MAIN_SEPARATOR_STR)
    }

    #[test]
    fn a_directory_that_cannot_be_read_fails_the_walk_and_is_named_from_the_scan_directory() {
        let directory = tree("scan-unreadable", &["src/a.py"]);
        let root = ScanRoot {
            directory: &directory,
            ignore_patterns: &[],
        };
        let failure = root
            .walk(&directory.join("src").join("gone"), &mut Vec::new())
            .unwrap_err();
        assert!(
            slash_separated(&failure).starts_with("Could not read directory src/gone: "),
            "{failure}"
        );
    }

    #[test]
    fn a_directory_yields_its_supported_files_in_sorted_order_without_pruned_directories() {
        let directory = tree(
            "scan-walk",
            &[
                "b.py",
                "a/z.ts",
                "a/notes.txt",
                "Z.py",
                "node_modules/x.py",
                "a/target/y.rs",
                "a/bin",
            ],
        );
        assert_eq!(scan(&directory, &["."], &[]), ["Z.py", "a/z.ts", "b.py"]);
    }

    #[test]
    fn ignore_patterns_remove_files_and_whole_directories() {
        let directory = tree(
            "scan-ignore",
            &["keep.py", "gen/a.py", "src/api.generated.ts", "src/api.ts"],
        );
        assert_eq!(
            scan(&directory, &["."], &["gen", "*.generated.ts"]),
            ["keep.py", "src/api.ts"]
        );
        assert_eq!(
            scan(&directory, &["gen", "gen/a.py"], &["gen"]),
            [] as [&str; 0]
        );
    }

    #[test]
    fn inputs_may_overlap_be_missing_or_be_unsupported() {
        let directory = tree(
            "scan-inputs",
            &["src/a.py", "src/b.py", "readme.md", "target/t.py"],
        );
        assert_eq!(
            scan(
                &directory,
                &["src", "src/a.py", "missing", "readme.md"],
                &[]
            ),
            ["src/a.py", "src/b.py"]
        );
        assert_eq!(
            scan(&directory, &["target"], &[]),
            ["target/t.py"],
            "a named directory is scanned"
        );
    }

    #[test]
    fn a_double_star_reaches_every_depth_and_a_star_stays_in_one_name() {
        let directory = tree(
            "scan-wildcard",
            &[
                "src/a.py",
                "src/deep/b.PY",
                "src/c.ts",
                "src/node_modules/d.py",
                "src/gen/e.py",
                "top.py",
            ],
        );
        let found = |pattern: &str| scan(&directory, &[&native(pattern)], &["gen"]);
        assert_eq!(found("src/**/*.py"), ["src/a.py", "src/deep/b.PY"]);
        assert_eq!(found("**/*.py"), ["src/a.py", "src/deep/b.PY", "top.py"]);
        assert_eq!(found("*.py"), ["top.py"]);
        assert_eq!(found("src/*"), ["src/a.py", "src/c.ts"]);
        assert_eq!(found("src/*/*.py"), ["src/deep/b.PY"]);
        assert_eq!(found("*/a.py"), ["src/a.py"]);
        assert_eq!(found("missing/**/*.py"), [] as [&str; 0]);
        assert_eq!(found("gen*/**/*.py"), [] as [&str; 0]);
    }

    #[test]
    fn every_component_of_a_wildcard_is_matched() {
        let directory = tree(
            "scan-wildcard-shape",
            &[
                "src/a/x.py",
                "src/b/y.py",
                "src/b/z.ts",
                "src/b/config.hpp.in",
            ],
        );
        let found = |pattern: &str| scan(&directory, &[&native(pattern)], &[]);
        assert_eq!(found("src/a*/*.py"), ["src/a/x.py"]);
        assert_eq!(found("src/**/*y.py"), ["src/b/y.py"]);
        assert_eq!(found("src/**/y.*"), ["src/b/y.py"]);
        assert_eq!(found("**/*.hpp.in"), ["src/b/config.hpp.in"]);
        assert_eq!(
            found("src/**"),
            [
                "src/a/x.py",
                "src/b/config.hpp.in",
                "src/b/y.py",
                "src/b/z.ts"
            ]
        );
    }

    #[test]
    fn a_wildcard_in_an_ignored_directory_names_nothing() {
        let directory = tree("scan-wildcard-ignored", &["build-out/a.py", "src/a.py"]);
        let found = |pattern: &str| scan(&directory, &[&native(pattern)], &["build*"]);
        assert_eq!(found("build-out/**/*.py"), [] as [&str; 0]);
        assert_eq!(found("**/*.py"), ["src/a.py"]);
    }

    #[test]
    fn a_wildcard_spelled_with_slashes_names_its_directory_on_every_platform() {
        let directory = tree("scan-wildcard-slashes", &["src/a.py", "top.py"]);
        assert_eq!(scan(&directory, &["src/**/*.py"], &[]), ["src/a.py"]);
    }
}
