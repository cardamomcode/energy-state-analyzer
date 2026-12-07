//! # Source
//!
//! Reading one file and analyzing it, for both modes.

use std::fs;
use std::path::Path;

use esa_core::Grammar;
use esa_core::analyze::{SourceFile, analyze};
use esa_core::options::Options;
use esa_core::violation::Violation;

/// Whether a grammar handles a file of this name.
pub fn is_supported(file_name: &str) -> bool {
    Grammar::for_file_name(file_name).is_some()
}

/// The two names a file goes by.
///
/// decision: the analysis knows a file by its path from its project's root (`project`), which is
/// the working directory unless a nested configuration governs the file, and not by its absolute
/// path. Rules that read the path, such as the test-file
/// check, then give the same answer wherever the project is checked out: a checkout under
/// `~/tests/` is not a tree of test files.
#[derive(Clone, Copy)]
pub struct FileNames<'a> {
    /// The path as the caller gave it, which selects the grammar and names the file in a failure.
    pub given: &'a str,
    /// The path from the project's root, which the rules see.
    pub reported: &'a str,
}

/// The findings of a file's bytes.
///
/// decision: invalid UTF-8 is replaced, not rejected, as the reference's reader does.
pub fn analyze_named(
    names: FileNames,
    bytes: &[u8],
    options: &Options,
) -> Result<Vec<Violation>, String> {
    let given = names.given;
    let grammar =
        Grammar::for_file_name(given).ok_or_else(|| format!("Unsupported file type: {given}"))?;
    let source = String::from_utf8_lossy(bytes);
    let file = SourceFile {
        name: names.reported,
        text: &source,
    };
    analyze(file, grammar, options).map_err(|error| format!("Could not analyze {given}: {error}"))
}

/// The findings of the file at `path`.
pub fn read_and_analyze(
    names: FileNames,
    path: &Path,
    options: &Options,
) -> Result<Vec<Violation>, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("Could not read {}: {error}", names.given))?;
    analyze_named(names, &bytes, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &[u8] = b"def f(x):\n    return x * 42\n";

    fn findings(names: FileNames) -> usize {
        analyze_named(names, SOURCE, &Options::default())
            .expect("the sample is analyzed")
            .len()
    }

    #[test]
    fn a_test_directory_above_the_working_directory_does_not_make_a_test_file() {
        assert_eq!(
            findings(FileNames {
                given: "/home/me/tests/project/src/a.py",
                reported: "src/a.py",
            }),
            1
        );
    }

    #[test]
    fn a_test_directory_in_the_reported_path_makes_a_test_file() {
        assert_eq!(
            findings(FileNames {
                given: "/home/me/project/tests/a.py",
                reported: "tests/a.py",
            }),
            0
        );
    }

    #[test]
    fn the_given_name_selects_the_grammar_and_names_the_file_in_a_failure() {
        let failure = analyze_named(
            FileNames {
                given: "/home/me/notes.txt",
                reported: "notes.py",
            },
            SOURCE,
            &Options::default(),
        );
        assert_eq!(
            failure,
            Err("Unsupported file type: /home/me/notes.txt".to_owned())
        );
    }
}
