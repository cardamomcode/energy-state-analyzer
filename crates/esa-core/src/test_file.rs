//! # Test file
//!
//! Decides from a path alone whether a file holds tests. The literal detectors use it to leave
//! test code out unless a run asks for it.

use crate::text::is_js_blank;

/// The word that marks a test in a path segment or a file name.
const TEST_WORD: &str = "test";
/// The plural, which marks a test directory, and a test file only for Rust.
const TESTS_WORD: &str = "tests";
const RUST_SUFFIX: &str = ".rs";
/// Characters that separate the words of a file name stem.
const WORD_SEPARATORS: [char; 4] = [' ', '_', '-', '.'];

/// The words of a file name stem: split at separators and where a lower-case letter or digit is
/// followed by an upper-case letter.
///
/// decision: words and not a substring search — `latest_pricing.py` contains "test" and must still
/// be analyzed.
/// assumption: letter case and digits are classified by Rust's Unicode tables; the reference uses
/// .NET's categories, which agree for ASCII and may differ for rare characters of other scripts.
fn words(stem: &str) -> Vec<String> {
    let mut separated = String::new();
    let mut previous: Option<char> = None;
    for current in stem.chars() {
        let camel_case_boundary = previous.is_some_and(|before| {
            (before.is_lowercase() || before.is_numeric()) && current.is_uppercase()
        });
        if camel_case_boundary {
            separated.push(' ');
        }
        separated.push(current);
        previous = Some(current);
    }
    separated
        .split(WORD_SEPARATORS)
        .filter(|word| !is_js_blank(word))
        .map(str::to_lowercase)
        .collect()
}

/// Whether a path names a test file: any path segment is `test` or `tests` in any letter case, or
/// the file name's stem starts or ends with the word `test` (for a `.rs` file, also `tests`).
///
/// invariant: every segment of the path as given counts, so the answer for an absolute path also
/// depends on the directories above the project.
pub fn is_test_file(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized
        .split('/')
        .filter(|segment| !is_js_blank(segment))
        .collect();
    let is_test_directory =
        |segment: &&str| matches!(segment.to_lowercase().as_str(), TEST_WORD | TESTS_WORD);
    if segments.iter().any(is_test_directory) {
        return true;
    }

    let base_name = segments.last().copied().unwrap_or("");
    let stem = match base_name.rfind('.') {
        Some(extension_start) if extension_start > 0 => &base_name[..extension_start],
        _ => base_name,
    };
    let is_rust_file = base_name.to_lowercase().ends_with(RUST_SUFFIX);
    let is_test_word = |word: &String| word == TEST_WORD || (is_rust_file && word == TESTS_WORD);

    let words = words(stem);
    words.first().is_some_and(is_test_word) || words.last().is_some_and(is_test_word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_or_tests_directory_anywhere_in_the_path_marks_a_test_file() {
        for path in [
            "test/a.py",
            "src/Tests/a.py",
            "/home/x/tests/project/src/a.py",
            "a\\test\\b.py",
        ] {
            assert!(is_test_file(path), "{path}");
        }
        assert!(!is_test_file("src/testing/a.py"));
    }

    #[test]
    fn the_word_test_at_either_end_of_the_stem_marks_a_test_file() {
        for path in [
            "test_pricing.py",
            "pricing_test.py",
            "PricingTest.kt",
            "testPricing.ts",
            "pricing.test.ts",
            "Test.cs",
        ] {
            assert!(is_test_file(path), "{path}");
        }
    }

    #[test]
    fn test_inside_another_word_or_in_the_middle_does_not() {
        for path in [
            "latest_pricing.py",
            "contest.py",
            "a_test_b.py",
            "Testing.cs",
            "attestation.rs",
        ] {
            assert!(!is_test_file(path), "{path}");
        }
    }

    #[test]
    fn the_plural_marks_a_file_only_for_rust() {
        assert!(is_test_file("tests.rs"));
        assert!(is_test_file("parser_tests.RS"));
        assert!(!is_test_file("parser_tests.py"));
    }

    #[test]
    fn a_dot_file_keeps_its_whole_name_as_the_stem() {
        assert!(is_test_file(".test"));
        assert!(!is_test_file(""));
    }
}
