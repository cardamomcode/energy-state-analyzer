//! # Scan
//!
//! Expanding the paths given on the command line into the set of source files to analyze: every
//! supported file under a directory, minus dependency and build directories and whatever
//! `.esaignore` excludes.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use esa_core::Grammar;

use crate::ignore::is_ignored;
use crate::paths::{relative, resolve, slash_separated};

/// Directory names never walked into: dependencies, build output, caches, and environments.
///
/// invariant: an entry with one of these names is skipped whether it is a directory or a file, and
/// only while walking — a directory named on the command line is scanned whatever its name.
const PRUNED_NAMES: [&str; 24] = [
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
];

const WILDCARD: char = '*';
/// A separator accepted in a wildcard on every platform.
const SLASH: char = '/';
const CURRENT_DIRECTORY: &str = ".";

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
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        let relative = slash_separated(&relative(self.directory, path));
        is_ignored(&relative, &name, self.ignore_patterns)
    }

    /// Every supported file beneath `directory`, in no particular order.
    ///
    /// invariant: symbolic links are neither followed nor collected, so a link cycle cannot make
    /// the walk endless.
    fn walk(&self, directory: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let (path, kind) = (entry.path(), entry.file_type()?);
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

    /// The supported files a wildcard input names: everything beneath the directory in front of
    /// its first `*`, kept when its path ends with the pattern's literal suffix.
    ///
    /// decision: only the form `dir/**/*.suffix` is meant. The directory is whatever precedes
    /// the last separator in front of the first `*` (the current directory without one), and the
    /// suffix is whatever follows the last `*`. Nothing between the two is read, so no glob
    /// engine with semantics of its own is involved, and a compound suffix such as `.hpp.in`
    /// stays exact.
    /// invariant: the directory ends at the last `/` or platform separator, so on Windows a
    /// pattern may be spelled either way: `src/**/*.py` and `src\**\*.py` both scan `src`.
    /// invariant: the suffix filters only when it starts with a dot; it is compared without
    /// regard to letter case. A directory that does not exist yields nothing, and the directory
    /// itself is not tested against the ignore patterns.
    fn expand_wildcard(&self, pattern: &str, files: &mut Vec<PathBuf>) -> io::Result<()> {
        let first_star = pattern.find(WILDCARD).unwrap_or(pattern.len());
        let directory = match pattern[..first_star].rfind([MAIN_SEPARATOR, SLASH]) {
            Some(end) => &pattern[..end],
            None => CURRENT_DIRECTORY,
        };
        let suffix = pattern
            .rfind(WILDCARD)
            .map_or("", |last_star| &pattern[last_star + WILDCARD.len_utf8()..]);
        let extension = suffix.starts_with('.').then(|| suffix.to_lowercase());

        let path = resolve(self.directory, directory);
        let is_directory =
            !directory.is_empty() && fs::metadata(&path).is_ok_and(|found| found.is_dir());
        if !is_directory {
            return Ok(());
        }
        let mut beneath = Vec::new();
        self.walk(&path, &mut beneath)?;
        files.extend(beneath.into_iter().filter(|file| {
            extension
                .as_ref()
                .is_none_or(|extension| file.to_string_lossy().to_lowercase().ends_with(extension))
        }));
        Ok(())
    }

    /// The supported files an input names: the file itself, everything beneath a directory, or
    /// what a wildcard matches. An input that does not exist, is unsupported, or is ignored
    /// contributes nothing.
    fn expand(&self, input: &str, files: &mut Vec<PathBuf>) -> io::Result<()> {
        if is_wildcard(input) {
            return self.expand_wildcard(input, files);
        }
        let path = resolve(self.directory, input);
        let Ok(metadata) = fs::metadata(&path) else {
            return Ok(());
        };
        if self.ignores(&path) {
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
pub fn supported_files(inputs: &[String], root: &ScanRoot) -> io::Result<Vec<PathBuf>> {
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
    use crate::test_support::scratch_directory;

    /// A fresh directory under the build's temporary directory holding the given files.
    fn tree(name: &str, files: &[&str]) -> PathBuf {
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
    fn a_wildcard_names_every_file_with_its_suffix_beneath_its_directory() {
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
        assert_eq!(found("*.py"), ["src/a.py", "src/deep/b.PY", "top.py"]);
        assert_eq!(found("src/*"), ["src/a.py", "src/c.ts", "src/deep/b.PY"]);
        assert_eq!(found("missing/**/*.py"), [] as [&str; 0]);
    }

    #[test]
    fn only_the_directory_before_the_first_star_and_the_suffix_after_the_last_are_read() {
        let directory = tree(
            "scan-wildcard-shape",
            &["src/a/x.py", "src/b/y.py", "src/b/z.ts"],
        );
        let found = |pattern: &str| scan(&directory, &[&native(pattern)], &[]);
        // The part between the stars is not a filter.
        assert_eq!(found("src/a*/*.py"), ["src/a/x.py", "src/b/y.py"]);
        // A suffix that does not start with a dot is not a filter either.
        assert_eq!(
            found("src/**/*y.py"),
            ["src/a/x.py", "src/b/y.py", "src/b/z.ts"]
        );
    }

    #[test]
    fn a_wildcard_spelled_with_slashes_names_its_directory_on_every_platform() {
        let directory = tree("scan-wildcard-slashes", &["src/a.py", "top.py"]);
        assert_eq!(scan(&directory, &["src/**/*.py"], &[]), ["src/a.py"]);
    }
}
