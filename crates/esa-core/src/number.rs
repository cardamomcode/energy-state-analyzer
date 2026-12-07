//! # Number
//!
//! Reads the value of numeric literal text as the supported languages spell it: decimal numbers,
//! other radixes, digit separators, and type suffixes.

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
/// suffixes such as `10L` or `1j` are not numbers here; `literal_value` reads those.
fn parse_decimal(text: &str) -> Option<f64> {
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

/// The separators the supported languages allow between digits: `1_000` and C++'s `1'000`.
const DIGIT_SEPARATORS: [char; 2] = ['_', '\''];
/// What separates the radix from the digits in Erlang: `16#FF`.
const RADIX_MARK: char = '#';
const LARGEST_RADIX: u32 = 36;
const HEXADECIMAL: u32 = 16;
const OCTAL: u32 = 8;
const BINARY: u32 = 2;
/// The letters that may follow the digits of a prefixed literal as a type suffix (`0xFFuL`,
/// `0b1010uy`, `0x10n`). None of them is a hexadecimal digit.
const PREFIXED_SUFFIX_LETTERS: &str = "uUlLyYsSnN";

/// The radix a prefix names, and the text after the prefix.
fn prefixed(text: &str) -> Option<(u32, &str)> {
    let rest = text.strip_prefix('0')?;
    let radix = match rest.chars().next()? {
        'x' | 'X' => HEXADECIMAL,
        'o' | 'O' => OCTAL,
        'b' | 'B' => BINARY,
        _ => return None,
    };
    Some((radix, &rest[1..]))
}

/// The value of a run of digits in a radix, or `None` when the run is empty or holds anything
/// that is not a digit of that radix.
///
/// decision: the value is accumulated as a float, so a literal wider than any integer type still
/// has one. Above 2^53 it is approximate, which is how every other literal is read too.
fn digits_value(digits: &str, radix: u32) -> Option<f64> {
    if digits.is_empty() {
        return None;
    }
    digits.chars().try_fold(0.0, |value, digit| {
        Some(value * f64::from(radix) + f64::from(digit.to_digit(radix)?))
    })
}

/// The value of an Erlang literal with an explicit radix, `16#FF`.
fn radix_marked(text: &str) -> Option<f64> {
    let (radix, digits) = text.split_once(RADIX_MARK)?;
    let radix: u32 = radix.parse().ok().filter(|radix| *radix <= LARGEST_RADIX)?;
    digits_value(digits, radix)
}

/// The value of numeric literal text in any spelling of the supported languages, or `None` when
/// the text is not a number this reader knows.
///
/// - digit separators are ignored: `1_000`, `1'000`
/// - `0x`, `0o`, and `0b` name a radix, and so does Erlang's `16#FF`
/// - a type suffix is ignored: `10L`, `1.5f`, `0xFFu`, `3j`
///
/// decision: an imaginary literal (`3j`) has the value of its digits. It is as unnamed as any
/// other number, and the allowlist holds real values.
/// decision: a leading zero does not make a literal octal (`017` is 17). The languages disagree
/// about it, and either reading leaves the literal outside the default allowlist.
/// invariant: hexadecimal floats (`0x1p3`) are not read.
pub fn literal_value(text: &str) -> Option<f64> {
    let plain: String = text
        .chars()
        .filter(|character| !DIGIT_SEPARATORS.contains(character))
        .collect();
    if let Some((radix, rest)) = prefixed(&plain) {
        let digits = rest.trim_end_matches(|letter| PREFIXED_SUFFIX_LETTERS.contains(letter));
        return digits_value(digits, radix);
    }
    if plain.contains(RADIX_MARK) {
        return radix_marked(&plain);
    }
    parse_decimal(&plain).or_else(|| {
        parse_decimal(plain.trim_end_matches(|letter: char| letter.is_ascii_alphabetic()))
    })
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

    #[test]
    fn other_radixes_have_their_value() {
        let expected = [
            ("0x2A", 42.0),
            ("0XFF", 255.0),
            ("0b101", 5.0),
            ("0o17", 15.0),
            ("0o755", 493.0),
            ("0O17", 15.0),
            ("8#777", 511.0),
            ("16#FF", 255.0),
            ("2#101", 5.0),
            ("0x00", 0.0),
            ("0xFFFF_FFFF", 4_294_967_295.0),
            ("0xFFuL", 255.0),
            ("0b1010uy", 10.0),
            ("0x10n", 16.0),
        ];
        for (text, value) in expected {
            assert_eq!(literal_value(text), Some(value), "{text}");
        }
    }

    #[test]
    fn separators_and_suffixes_are_ignored() {
        let expected = [
            ("1_000", 1000.0),
            ("1'000'000", 1_000_000.0),
            ("10L", 10.0),
            ("1.5f", 1.5),
            ("1e3f", 1000.0),
            ("3j", 3.0),
            ("42", 42.0),
            ("1e3", 1000.0),
        ];
        for (text, value) in expected {
            assert_eq!(literal_value(text), Some(value), "{text}");
        }
    }

    #[test]
    fn text_that_is_no_number_has_no_value() {
        for text in ["", "0x", "0xG", "0b2", "0x1p3", "37#1", "16#", "abc", "1 2"] {
            assert_eq!(literal_value(text), None, "{text:?}");
        }
    }
}
