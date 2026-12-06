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

/// `text` without leading and trailing JavaScript whitespace.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// Whether `text` is empty or holds only JavaScript whitespace.
pub fn is_js_blank(text: &str) -> bool {
    text.chars().all(is_js_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trimming_follows_the_javascript_whitespace_set() {
        assert_eq!(js_trim("\u{FEFF} a b \r\n"), "a b");
        assert_eq!(js_trim("\u{85}a"), "\u{85}a");
        assert!(is_js_blank(" \t\u{A0}") && is_js_blank(""));
        assert!(!is_js_blank(" x "));
    }
}
