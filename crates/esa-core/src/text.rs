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

/// `text` without its first and last UTF-16 code unit, as the reference strips the delimiters of
/// a literal; `None` when the text has fewer than two units.
///
/// invariant: exactly one unit is removed at each end whatever it is, so a prefixed or
/// triple-quoted string keeps part of its delimiters.
pub fn without_delimiters(text: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    match units.as_slice() {
        [_, inner @ .., _] => Some(String::from_utf16_lossy(inner)),
        _ => None,
    }
}

/// The length of `text` in UTF-16 code units, which is what the reference's string length counts.
pub fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiters_are_one_code_unit_at_each_end() {
        assert_eq!(without_delimiters("\"key\"").as_deref(), Some("key"));
        assert_eq!(without_delimiters("''").as_deref(), Some(""));
        assert_eq!(without_delimiters("r'x'").as_deref(), Some("'x"));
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
