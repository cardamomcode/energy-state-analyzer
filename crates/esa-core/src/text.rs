//! # Text
//!
//! Text rules the reference implementation inherits from its JavaScript runtime, kept in one
//! place so every port of a "trim" or "is blank" check uses the same definition.

/// Whether a character is whitespace to JavaScript's `\s` and `String.prototype.trim`.
///
/// invariant: this is the ECMAScript set, which differs from Unicode `White_Space` — U+FEFF (the
/// byte-order mark) is included and U+0085 is not. A file that starts with a byte-order mark
/// therefore trims the same way here as in the reference.
pub fn is_js_whitespace(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{B}' | '\u{C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// Whether a UTF-16 unit is whitespace to the reference's `Char.IsWhiteSpace`: the Unicode
/// `White_Space` characters of the basic plane. Half of a surrogate pair never is.
///
/// invariant: unlike `is_js_whitespace`, U+0085 is included and U+FEFF is not.
pub fn is_dotnet_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

/// The reference's string order: by UTF-16 unit, which differs from Rust's order only for
/// characters outside the basic plane.
pub fn sort_by_utf16(texts: &mut [&str]) {
    texts.sort_by(|first, second| first.encode_utf16().cmp(second.encode_utf16()));
}

/// `text` without leading and trailing JavaScript whitespace.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// Whether `text` is empty or holds only JavaScript whitespace.
pub fn is_js_blank(text: &str) -> bool {
    text.chars().all(is_js_whitespace)
}

/// The characters that open and close a string literal in the supported languages.
const QUOTES: [char; 3] = ['"', '\'', '`'];
/// How many quotes open a triple-quoted string.
const TRIPLE: usize = 3;
/// What surrounds the quotes of a Rust raw string: `r#"…"#`.
const RAW_GUARD: char = '#';

/// Whether `text` may stand in front of a literal's opening quote: the letters of a prefix
/// (`r`, `b`, `u8`, `L`), a verbatim or interpolation mark (`@`, `$`), and raw-string guards.
fn is_prefix(text: &str) -> bool {
    text.chars()
        .all(|mark| mark.is_ascii_alphanumeric() || matches!(mark, '@' | '$' | RAW_GUARD))
}

/// Whether `text` may follow a literal's closing quote: raw-string guards, or the letters of a
/// suffix (F#'s `"…"B`, a C++ literal operator).
fn is_suffix(text: &str) -> bool {
    text.chars()
        .all(|mark| mark.is_ascii_alphanumeric() || matches!(mark, '_' | RAW_GUARD))
}

/// What marks a C++ raw string in front of its quote: `R"x(…)x"`, also after an encoding (`u8R`).
const CPP_RAW_MARK: char = 'R';

/// The content of a C++ raw string between its inner delimiters, given what stands between the
/// quotes: `x(raw)x` holds `raw`. `None` when the two delimiters differ or a parenthesis is
/// missing.
fn between_raw_delimiters(quoted: &str) -> Option<&str> {
    let (delimiter, rest) = quoted.split_once('(')?;
    rest.strip_suffix(delimiter)?.strip_suffix(')')
}

/// The content of a quoted literal with a prefix, a suffix, or tripled quotes, or `None` when
/// `text` does not have that shape.
fn quoted_content(text: &str) -> Option<&str> {
    let open = text.find(QUOTES)?;
    let quote = text[open..].chars().next()?;
    let close = text.rfind(quote).filter(|close| *close > open)?;
    if !is_prefix(&text[..open]) || !is_suffix(&text[close + quote.len_utf8()..]) {
        return None;
    }
    let quoted = &text[open..close + quote.len_utf8()];
    let tripled = quote.to_string().repeat(TRIPLE);
    let width = if quoted.len() >= 2 * tripled.len()
        && quoted.starts_with(&tripled)
        && quoted.ends_with(&tripled)
    {
        tripled.len()
    } else {
        quote.len_utf8()
    };
    let content = &quoted[width..quoted.len() - width];
    let raw = text[..open].ends_with(CPP_RAW_MARK);
    Some(
        raw.then(|| between_raw_delimiters(content))
            .flatten()
            .unwrap_or(content),
    )
}

/// The content of a string literal: its text without the delimiters.
///
/// A prefix (`r"raw"`, `b"bytes"`, `@"verbatim"`, `u8"text"`), a suffix (`"bytes"B`), tripled
/// quotes (`"""text"""`), and the guards of a Rust raw string (`r#"text"#`) are all delimiters,
/// so two spellings of one string have the same content.
///
/// invariant: text that is not a quoted literal loses its first and last character; `None` when
/// it has fewer than two.
/// decision: escapes are not interpreted. `"a\n"` and a string holding a real line break stay
/// different contents, which only matters to counting repeats of one value.
/// invariant: a C++ raw string (`R"x(…)x"`) loses its inner delimiters and parentheses too.
/// tradeoff: the raw mark is read from the text, so a Python `R"x(a)x"` has the content `a`.
/// Both spellings are rare, and the content only decides which literals count as repeats.
pub fn without_delimiters(text: &str) -> Option<String> {
    if let Some(content) = quoted_content(text) {
        return Some(content.to_owned());
    }
    let mut characters = text.chars();
    characters.next()?;
    characters.next_back()?;
    Some(characters.as_str().to_owned())
}

/// The length of `text` in UTF-16 code units, which is what the reference's string length counts.
pub fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_loses_its_quotes_prefix_suffix_and_guards() {
        let expected = [
            ("\"key\"", "key"),
            ("''", ""),
            ("`tpl`", "tpl"),
            ("r'x'", "x"),
            ("rb\"x\"", "x"),
            ("\"\"\"tri\"\"\"", "tri"),
            ("'\'\'tri\'\''", "tri"),
            ("\"\"\"\"\"\"", ""),
            ("\"\"", ""),
            ("r#\"raw \"x\"\"#", "raw \"x\""),
            ("@\"c:\\dir\"", "c:\\dir"),
            ("$@\"x\"", "x"),
            ("u8\"x\"", "x"),
            ("\"x\"B", "x"),
            ("\"it's\"", "it's"),
            ("\"a\\\"b\"", "a\\\"b"),
            ("<x>", "x"),
            ("R\"(raw)\"", "raw"),
            ("R\"x(a)b)x\"", "a)b"),
            ("u8R\"x(raw)x\"", "raw"),
            ("R\"x(raw)y\"", "x(raw)y"),
            ("r\"x(raw)x\"", "x(raw)x"),
        ];
        for (text, content) in expected {
            assert_eq!(without_delimiters(text).as_deref(), Some(content), "{text}");
        }
        assert_eq!(without_delimiters("x"), None);
        assert_eq!(utf16_length("a\u{1F600}"), 3);
    }

    #[test]
    fn trimming_follows_the_javascript_whitespace_set() {
        assert_eq!(js_trim("\u{FEFF} a b \r\n"), "a b");
        assert_eq!(js_trim("\u{85}a"), "\u{85}a");
        assert!(is_js_blank(" \t\u{A0}") && is_js_blank(""));
        assert!(!is_js_blank(" x "));
    }
}
