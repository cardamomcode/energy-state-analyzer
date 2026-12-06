//! # Number
//!
//! Reads the value of numeric literal text the way the reference does, which is .NET's
//! `Double.TryParse` with the `Float` and `AllowThousands` styles.

use std::sync::LazyLock;

use regex::Regex;

/// The digits .NET accepts: an integral part with optional group separators and an optional
/// fraction, or a fraction alone, then an optional exponent.
static DIGITS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[0-9]+(?:,[0-9]*)*(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?")
        .expect("the pattern is valid")
});

fn is_white(character: char) -> bool {
    character == ' ' || ('\t'..='\r').contains(&character)
}

/// The value of decimal number text, or `None` when the text is not a plain decimal number.
///
/// White space may surround the number, one sign may lead it, and commas may group the integral
/// part. Trailing NUL characters are ignored.
///
/// invariant: hexadecimal, octal, and binary literals, digit separators such as `1_000`, and
/// suffixes such as `10L` or `1j` are not numbers here. An adapter that wants them read normalizes
/// the text first.
/// decision: the `nan` and `infinity` spellings .NET also accepts are left out — no supported
/// grammar gives them a numeric literal node.
pub fn parse_decimal(text: &str) -> Option<f64> {
    let unsigned = text.trim_start_matches(is_white);
    let (negative, body) = match unsigned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, unsigned.strip_prefix('+').unwrap_or(unsigned)),
    };
    let digits = DIGITS.find(body)?.as_str();
    let rest = body[digits.len()..]
        .trim_start_matches(is_white)
        .trim_end_matches('\0');
    if !rest.is_empty() {
        return None;
    }
    let value: f64 = digits.replace(',', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_decimal_spellings_have_their_value() {
        let expected = [
            ("42", 42.0),
            ("1.08", 1.08),
            ("1.", 1.0),
            (".5", 0.5),
            ("1e3", 1000.0),
            ("2.5E-1", 0.25),
            ("1.e2", 100.0),
        ];
        for (text, value) in expected {
            assert_eq!(parse_decimal(text), Some(value), "{text}");
        }
    }

    #[test]
    fn white_space_a_leading_sign_and_group_separators_are_allowed() {
        assert_eq!(parse_decimal(" -7 "), Some(-7.0));
        assert_eq!(parse_decimal("+7"), Some(7.0));
        assert_eq!(parse_decimal("1,000.5"), Some(1000.5));
        assert_eq!(parse_decimal("3\0"), Some(3.0));
    }

    #[test]
    fn other_radixes_separators_and_suffixes_are_not_numbers() {
        for text in [
            "0x1F", "0b101", "0o17", "1_000", "10L", "1j", "1.5f", "", ".", "e5", "- 7", "--7",
            "1 2",
        ] {
            assert_eq!(parse_decimal(text), None, "{text:?}");
        }
    }
}
