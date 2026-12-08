//! # Ignore
//!
//! `.esaignore` patterns: which paths a scan leaves out. The matcher is deliberately small: a
//! literal path, a bare name, or a file-name pattern with `*`. It is not a `.gitignore` engine.
//!
//! The text of the file in, patterns out, and a pattern against a relative path: no file is read
//! here. The command line reads the file; the editor's own matcher (`src/Core/Esaignore.fs`)
//! answers the same cases (`parity/ignore-cases.json`), which both sides test against.
//!
//! decision: matching is case-sensitive, as `.gitignore` is on Linux and macOS, on every platform.

use crate::text::js_trim;

const COMMENT_MARKER: char = '#';
/// What stands for any run of characters, in a pattern here and in a wildcard input.
pub const WILDCARD: char = '*';
/// What separates the components of a relative path and of a pattern.
const SEPARATOR: char = '/';
/// The separator of a Windows path, which no pattern uses.
const BACKSLASH: char = '\\';
const NEGATION: char = '!';
/// What would name the file's own directory.
const CURRENT_DIRECTORY_PREFIX: &str = "./";
/// What opens a comment after a pattern on the same line.
const TRAILING_COMMENT: &str = " #";

/// Why a line can never exclude a file, or `None` when it is a pattern this matcher reads.
///
/// decision: such a line is an error and not a pattern that matches nothing. It is written to
/// exclude something, and a scan that reads on would analyze what it was meant to leave out
/// without saying so. Each is a form a `.gitignore` reads and this matcher does not.
fn problem_with(pattern: &str) -> Option<&'static str> {
    UNREADABLE_FORMS
        .iter()
        .find(|(has_form, _)| has_form(pattern))
        .map(|(_, problem)| *problem)
}

/// Whether a pattern has one unreadable form, and what to say about that form.
type UnreadableForm = (fn(&str) -> bool, &'static str);

/// The forms this matcher does not read. The first that a pattern has is the one reported.
const UNREADABLE_FORMS: [UnreadableForm; 5] = [
    (
        |pattern| pattern.starts_with(NEGATION),
        "a pattern cannot be negated with !",
    ),
    (
        |pattern| pattern.starts_with(SEPARATOR) || pattern.starts_with(CURRENT_DIRECTORY_PREFIX),
        "a pattern is a path from this file's directory and starts with neither / nor ./",
    ),
    (
        |pattern| pattern.contains(TRAILING_COMMENT),
        "a comment has a line of its own",
    ),
    (
        |pattern| pattern.contains(BACKSLASH),
        "a pattern separates directories with /",
    ),
    (
        |pattern| pattern.contains(WILDCARD) && pattern.contains(SEPARATOR),
        "a pattern with * names one file or directory and holds no /",
    ),
];

/// The patterns of ignore-file text: one per line, without blank lines, `#` comment lines, or
/// trailing slashes. Otherwise every line that can never exclude a file, each with its number
/// and the reason.
pub fn parse_patterns(text: &str) -> Result<Vec<String>, Vec<String>> {
    let lines = text
        .split('\n')
        .map(js_trim)
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with(COMMENT_MARKER))
        .map(|(index, line)| (index + 1, line.trim_end_matches(SEPARATOR)));
    let (mut patterns, mut problems) = (Vec::new(), Vec::new());
    for (number, pattern) in lines {
        match problem_with(pattern) {
            Some(problem) => problems.push(format!("line {number}: {problem}: {pattern}")),
            None => patterns.push(pattern.to_owned()),
        }
    }
    if problems.is_empty() {
        Ok(patterns)
    } else {
        Err(problems)
    }
}

/// Whether a path is excluded. `relative` is its slash-separated path from the scan's directory.
///
/// invariant: a pattern containing `*` is matched against the path's last component alone; any
/// other pattern is matched against the whole relative path.
pub fn is_ignored(relative: &str, patterns: &[String]) -> bool {
    let name = relative.rsplit(SEPARATOR).next().unwrap_or(relative);
    patterns
        .iter()
        .any(|pattern| match pattern.contains(WILDCARD) {
            true => NamePattern(pattern).matches(name),
            false => PathPattern(pattern).matches(relative),
        })
}

/// A pattern without `*`.
struct PathPattern<'a>(&'a str);

impl PathPattern<'_> {
    /// A pattern with a slash matches that path and everything beneath it; one without matches
    /// any whole path component.
    fn matches(&self, relative: &str) -> bool {
        let Self(pattern) = *self;
        if pattern.contains(SEPARATOR) {
            relative == pattern
                || relative
                    .strip_prefix(pattern)
                    .is_some_and(|rest| rest.starts_with(SEPARATOR))
        } else {
            relative
                .split(SEPARATOR)
                .any(|component| component == pattern)
        }
    }
}

/// A pattern for one file or directory name, in which `*` stands for any run of characters. A
/// pattern without `*` matches only itself.
pub struct NamePattern<'a>(pub &'a str);

impl NamePattern<'_> {
    /// Match the literal pieces between `*`s in order: the first is a prefix of the name, the
    /// last a suffix, and the ones between appear in order without overlapping either end.
    ///
    /// decision: the two ends are anchored explicitly — with an empty first piece
    /// (`*.stories.tsx`) a running position would stay at zero and re-anchor the next piece as a
    /// prefix, and searching for the first occurrence of the last piece would reject `a.ts.ts`
    /// against `*.ts`.
    pub fn matches(&self, name: &str) -> bool {
        let Self(pattern) = *self;
        if !pattern.contains(WILDCARD) {
            return pattern == name;
        }
        let pieces: Vec<&str> = pattern.split(WILDCARD).collect();
        let (Some(prefix), Some(suffix)) = (pieces.first(), pieces.last()) else {
            return false;
        };
        if !name.starts_with(prefix) || !name.ends_with(suffix) {
            return false;
        }
        let suffix_start = name.len() - suffix.len();
        let middle = pieces.get(1..pieces.len() - 1).unwrap_or_default();
        let end_of_middle = middle.iter().try_fold(prefix.len(), |position, piece| {
            name.get(position..)?
                .find(piece)
                .map(|index| position + index + piece.len())
        });
        end_of_middle.is_some_and(|position| position <= suffix_start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(relative: &str, patterns: &[&str]) -> bool {
        let patterns: Vec<String> = patterns.iter().map(|pattern| pattern.to_string()).collect();
        is_ignored(relative, &patterns)
    }

    /// The cases both matchers answer: `src/Core/Esaignore.fs` reads the same file.
    fn cases() -> serde_json::Value {
        serde_json::from_str(include_str!("../../../parity/ignore-cases.json")).unwrap()
    }

    fn strings(value: &serde_json::Value) -> Vec<String> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn every_case_of_the_shared_table_is_answered_as_it_states() {
        let cases = cases();
        for case in cases["match"].as_array().unwrap() {
            assert_eq!(
                is_ignored(case["path"].as_str().unwrap(), &strings(&case["patterns"])),
                case["ignored"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
        for case in cases["parse"].as_array().unwrap() {
            let parsed = parse_patterns(case["text"].as_str().unwrap());
            let expected = match case.get("problems") {
                Some(problems) => Err(strings(problems)),
                None => Ok(strings(&case["patterns"])),
            };
            assert_eq!(parsed, expected, "{}", case["name"]);
        }
    }

    #[test]
    fn a_path_pattern_matches_itself_and_what_lies_beneath_it() {
        assert!(ignored("src/test/fixtures", &["src/test/fixtures"]));
        assert!(ignored(
            "src/test/fixtures/python/a.py",
            &["src/test/fixtures"]
        ));
        assert!(!ignored("src/test/fixtures2/a.py", &["src/test/fixtures"]));
        assert!(!ignored(
            "lib/src/test/fixtures/a.py",
            &["src/test/fixtures"]
        ));
    }

    #[test]
    fn a_bare_name_matches_a_whole_component_at_any_depth() {
        assert!(ignored("generated/a.py", &["generated"]));
        assert!(ignored("src/generated/deep/a.py", &["generated"]));
        assert!(ignored("src/generated", &["generated"]));
        assert!(!ignored("src/generated_code/a.py", &["generated"]));
    }

    #[test]
    fn a_star_pattern_matches_the_file_name_only() {
        assert!(ignored("src/api.generated.ts", &["*.generated.ts"]));
        assert!(ignored("a.ts.ts", &["*.ts"]));
        assert!(ignored("Button.stories.tsx", &["*.stories.tsx"]));
        assert!(ignored("test_api_v2.py", &["test_*_v2.py"]));
        assert!(ignored("abXcdYef", &["ab*cd*ef"]));
        assert!(!ignored("generated.ts/a.py", &["*.generated.ts"]));
        assert!(!ignored("abcab", &["abc*cab"]), "the ends may not overlap");
        assert!(
            !ignored("abYcdXef", &["ab*X*Y*ef"]),
            "middle pieces must appear in order"
        );
    }

    #[test]
    fn no_patterns_ignore_nothing() {
        assert!(!is_ignored("a.py", &[]));
    }
}
