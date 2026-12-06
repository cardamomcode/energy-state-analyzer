//! # Ignore
//!
//! `.esaignore` patterns: which paths a scan leaves out. The matcher is deliberately small: a
//! literal path, a bare name, or a file-name pattern with `*`. It is not a `.gitignore` engine.

use std::fs;
use std::io;
use std::path::Path;

use esa_core::text::js_trim;

/// The name of the ignore file read from the directory a scan runs in.
pub const FILE_NAME: &str = ".esaignore";

const COMMENT_MARKER: char = '#';
const WILDCARD: char = '*';

/// The patterns of ignore-file text: one per line, without blank lines, `#` comment lines, or
/// trailing slashes.
pub fn parse_patterns(text: &str) -> Vec<String> {
    text.split('\n')
        .map(js_trim)
        .filter(|line| !line.is_empty() && !line.starts_with(COMMENT_MARKER))
        .map(|line| line.trim_end_matches('/').to_owned())
        .collect()
}

/// The patterns of the ignore file in `directory`; none when the file does not exist.
pub fn load_patterns(directory: &Path) -> io::Result<Vec<String>> {
    match fs::read(directory.join(FILE_NAME)) {
        Ok(bytes) => Ok(parse_patterns(&String::from_utf8_lossy(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Whether a path is excluded. `relative` is its slash-separated path from the scan's directory
/// and `name` its last component.
///
/// invariant: a pattern containing `*` is matched against the name alone; any other pattern is
/// matched against the relative path.
pub fn is_ignored(relative: &str, name: &str, patterns: &[String]) -> bool {
    patterns
        .iter()
        .any(|pattern| match pattern.contains(WILDCARD) {
            true => matches_name_pattern(pattern, name),
            false => matches_literal(pattern, relative),
        })
}

/// A pattern with a slash matches that path and everything beneath it; one without matches any
/// whole path component.
fn matches_literal(pattern: &str, relative: &str) -> bool {
    if pattern.contains('/') {
        relative == pattern
            || relative
                .strip_prefix(pattern)
                .is_some_and(|rest| rest.starts_with('/'))
    } else {
        relative.split('/').any(|component| component == pattern)
    }
}

/// Match the literal pieces between `*`s in order: the first is a prefix of the name, the last a
/// suffix, and the ones between appear in order without overlapping either end.
///
/// decision: the two ends are anchored explicitly — with an empty first piece (`*.stories.tsx`) a
/// running position would stay at zero and re-anchor the next piece as a prefix, and searching for
/// the first occurrence of the last piece would reject `a.ts.ts` against `*.ts`.
fn matches_name_pattern(pattern: &str, name: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(relative: &str, pattern: &str) -> bool {
        let name = relative.rsplit('/').next().unwrap_or(relative);
        is_ignored(relative, name, &[pattern.to_owned()])
    }

    #[test]
    fn ignore_text_drops_comments_blank_lines_and_trailing_slashes() {
        let text = "\u{FEFF}# comment\n\n  src/test/fixtures/  \r\ngenerated\n*.generated.ts\n";
        assert_eq!(
            parse_patterns(text),
            ["src/test/fixtures", "generated", "*.generated.ts"]
        );
    }

    #[test]
    fn a_path_pattern_matches_itself_and_what_lies_beneath_it() {
        assert!(ignored("src/test/fixtures", "src/test/fixtures"));
        assert!(ignored(
            "src/test/fixtures/python/a.py",
            "src/test/fixtures"
        ));
        assert!(!ignored("src/test/fixtures2/a.py", "src/test/fixtures"));
        assert!(!ignored("lib/src/test/fixtures/a.py", "src/test/fixtures"));
    }

    #[test]
    fn a_bare_name_matches_a_whole_component_at_any_depth() {
        assert!(ignored("generated/a.py", "generated"));
        assert!(ignored("src/generated/deep/a.py", "generated"));
        assert!(ignored("src/generated", "generated"));
        assert!(!ignored("src/generated_code/a.py", "generated"));
    }

    #[test]
    fn a_star_pattern_matches_the_file_name_only() {
        assert!(ignored("src/api.generated.ts", "*.generated.ts"));
        assert!(ignored("a.ts.ts", "*.ts"));
        assert!(ignored("Button.stories.tsx", "*.stories.tsx"));
        assert!(ignored("test_api_v2.py", "test_*_v2.py"));
        assert!(ignored("abXcdYef", "ab*cd*ef"));
        assert!(!ignored("generated.ts/a.py", "*.generated.ts"));
        assert!(!ignored("abcab", "abc*cab"), "the ends may not overlap");
        assert!(
            !ignored("abYcdXef", "ab*X*Y*ef"),
            "middle pieces must appear in order"
        );
    }

    #[test]
    fn no_patterns_ignore_nothing() {
        assert!(!is_ignored("a.py", "a.py", &[]));
    }
}
