//! # Naming cohesion
//!
//! Decides from names alone whether a set of functions or classes reads as one domain: most of
//! the names share their first word or their last word.

use crate::languages::CallableView;

/// File name words that admit the file is a grab-bag.
/// The name a message gives a function or class that has none.
pub const ANONYMOUS: &str = "(anonymous)";
const UTILS_FILE_WORDS: [&str; 5] = ["util", "utils", "helper", "helpers", "common"];

/// How many characters the word starting `rest` has, or `None` when `rest` starts with a
/// separator.
///
/// invariant: a word is, tried in this order, an acronym that stops before the capital of the next
/// word (`URL` in `URLParser`), an optional capital followed by lower-case letters, a run of
/// capitals, or a run of digits. Only ASCII letters and digits form words.
fn word_length(rest: &[char]) -> Option<usize> {
    let run = |from: usize, accepts: fn(&char) -> bool| {
        rest[from..].iter().take_while(|c| accepts(c)).count()
    };
    let capitals = run(0, char::is_ascii_uppercase);
    let ends_before_next_word =
        capitals > 1 && rest.get(capitals).is_some_and(char::is_ascii_lowercase);
    let lowers_after = |from: usize| run(from, char::is_ascii_lowercase);
    if ends_before_next_word {
        Some(capitals - 1)
    } else if capitals == 1 && lowers_after(1) > 0 {
        Some(1 + lowers_after(1))
    } else if lowers_after(0) > 0 {
        Some(lowers_after(0))
    } else if capitals > 0 {
        Some(capitals)
    } else {
        Some(run(0, char::is_ascii_digit)).filter(|digits| *digits > 0)
    }
}

/// The lower-cased words of an identifier, split at underscores and other separators, at
/// camel-case and acronym boundaries, and between letters and digits.
///
/// decision: every boundary counts, so a shared word is found whatever naming convention a file
/// uses: `extractFoo`, `parse_json`, and `URLParser` all split.
pub fn split_into_words(text: &str) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    let mut words = Vec::new();
    let mut position = 0;
    while position < characters.len() {
        match word_length(&characters[position..]) {
            Some(length) => {
                words.push(
                    characters[position..position + length]
                        .iter()
                        .collect::<String>()
                        .to_ascii_lowercase(),
                );
                position += length;
            }
            None => position += 1,
        }
    }
    words
}

/// Whether a file's name, without its directories and final extension, has `util`, `utils`,
/// `helper`, `helpers`, or `common` as one of its words.
///
/// decision: a whole word and not a substring, so `commonwealth.ts` and `futileName.ts` are not
/// helper files.
/// invariant: a directory ends at `/` or `\\`, so a Windows path is read as any other and
/// `src\\utils\\orders.py` is not a helper file for the directory it is in.
pub fn is_utils_file_name(file_name: &str) -> bool {
    let base_name = file_name.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = base_name
        .rfind('.')
        .map_or(base_name, |dot| &base_name[..dot]);
    split_into_words(stem)
        .iter()
        .any(|word| UTILS_FILE_WORDS.contains(&word.as_str()))
}

/// The share of `words` that the most frequent word makes up; zero for no words.
fn dominant_share(words: &[&str]) -> f64 {
    let most_frequent = words
        .iter()
        .map(|word| words.iter().filter(|other| other == &word).count())
        .max();
    most_frequent.map_or(0.0, |count| count as f64 / words.len() as f64)
}

/// Whether one first word, or one last word, recurs in at least `min_share` of the names that
/// have any word.
///
/// decision: function names and class names are judged by this one definition, so function sprawl
/// and class relatedness cannot disagree on what a dominant affix is. Both ends are checked,
/// because some conventions put the domain word last (`parseDate`, `formatDate`).
pub fn looks_like_single_domain_by_names(names: &[String], min_share: f64) -> bool {
    let worded: Vec<Vec<String>> = names
        .iter()
        .map(|name| split_into_words(name))
        .filter(|words| !words.is_empty())
        .collect();
    let leading: Vec<&str> = worded
        .iter()
        .filter_map(|words| words.first())
        .map(String::as_str)
        .collect();
    let trailing: Vec<&str> = worded
        .iter()
        .filter_map(|words| words.last())
        .map(String::as_str)
        .collect();
    !leading.is_empty()
        && (dominant_share(&leading) >= min_share || dominant_share(&trailing) >= min_share)
}

/// Whether the named callables share a first or last word; an unnamed callable has no words.
pub fn looks_like_single_domain(callables: &[&CallableView], min_share: f64) -> bool {
    let names: Vec<String> = callables
        .iter()
        .map(|callable| callable.binding_name.clone().unwrap_or_default())
        .collect();
    looks_like_single_domain_by_names(&names, min_share)
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_split_at_every_kind_of_boundary() {
        assert_eq!(split_into_words("extractFoo"), ["extract", "foo"]);
        assert_eq!(split_into_words("parse_json"), ["parse", "json"]);
        assert_eq!(split_into_words("URLParser"), ["url", "parser"]);
        assert_eq!(
            split_into_words("HTTP2Server_v10X"),
            ["http", "2", "server", "v", "10", "x"]
        );
        assert_eq!(split_into_words("ABC"), ["abc"]);
        assert!(split_into_words("__é__").is_empty());
    }

    #[test]
    fn a_helper_file_is_named_by_a_whole_word() {
        assert!(
            is_utils_file_name("/src/string_utils.py")
                && is_utils_file_name("commonHelpers.test.ts")
        );
        assert!(
            !is_utils_file_name("src\\utils\\orders.py")
                && is_utils_file_name("src\\orders\\string_utils.py")
                && !is_utils_file_name("src/utils/commonwealth.py")
                && !is_utils_file_name("futileName.ts")
        );
    }

    #[test]
    fn a_dominant_first_or_last_word_makes_one_domain() {
        let names = |list: &[&str]| {
            list.iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<String>>()
        };
        assert!(looks_like_single_domain_by_names(
            &names(&["parse_date", "format_date", "date"]),
            0.7
        ));
        assert!(looks_like_single_domain_by_names(
            &names(&["get_a", "get_b", "get_c", "put"]),
            0.7
        ));
        assert!(!looks_like_single_domain_by_names(
            &names(&["get_a", "put_b", "del_c"]),
            0.7
        ));
        assert!(!looks_like_single_domain_by_names(&names(&["", "_"]), 0.0));
    }
}
