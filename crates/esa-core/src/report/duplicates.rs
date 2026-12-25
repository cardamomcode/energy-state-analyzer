//! # Duplicates report
//!
//! The groups of duplicated code as Markdown, for reading, and as JSON, for tools.

use serde_json::{Value, json};

use super::file_limit::FileLimit;
use crate::duplicates::{Group, Settings};

/// A group with what its copies disagree on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub group: Group,
    /// For each name that is not the same in every copy, what each copy calls it
    /// (`duplicates::differences`). Empty when the copies are the same text.
    pub differences: Vec<Vec<String>>,
}

/// What a run compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compared {
    /// How many files were read.
    pub files: usize,
    /// How many groups were found, shown or not.
    pub groups: usize,
    pub settings: Settings,
}

/// How many groups a limit shows of `found`.
pub fn shown_count(limit: FileLimit, found: usize) -> usize {
    match limit {
        FileLimit::Worst(count) => count.get().min(found),
        FileLimit::Every => found,
    }
}

/// How many distinct values a differing name takes before the list is cut short.
const VALUES_SHOWN: usize = 4;

fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// One differing name: the distinct things the copies call it, in the order of the copies.
fn difference_line(values: &[String]) -> String {
    let mut distinct: Vec<&String> = Vec::new();
    for value in values {
        if !distinct.contains(&value) {
            distinct.push(value);
        }
    }
    let shown: Vec<String> = distinct
        .iter()
        .take(VALUES_SHOWN)
        .map(|value| format!("`{value}`"))
        .collect();
    let more = match distinct.len().saturating_sub(VALUES_SHOWN) {
        0 => String::new(),
        count => format!(", and {count} more"),
    };
    format!("  - {}{more}", shown.join(", "))
}

fn section(number: usize, described: &Described) -> String {
    let group = &described.group;
    let differing = match described.differences.len() {
        0 => "identical".to_owned(),
        count => format!("differing in {}", plural(count, "name")),
    };
    let title = format!(
        "## {number}. {} copies of {}, {differing}",
        group.copies.len(),
        plural(group.tokens, "token"),
    );
    let copies = group
        .copies
        .iter()
        .map(|copy| format!("- `{}:{}-{}`", copy.file, copy.lines.0, copy.lines.1));
    let differences: Vec<String> = match described.differences.as_slice() {
        [] => Vec::new(),
        differences => [String::new(), "Differs in:".to_owned(), String::new()]
            .into_iter()
            .chain(differences.iter().map(|values| difference_line(values)))
            .collect(),
    };
    [title, String::new()]
        .into_iter()
        .chain(copies)
        .chain(differences)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The groups as Markdown, without a trailing newline.
///
/// invariant: with no group the report is the title and one sentence that says what was looked
/// for, so an empty answer is not read as a failure to look.
/// invariant: the last line says how many groups were found and how many are shown, so a short
/// list is not taken for the whole.
pub fn render_duplicates_markdown(shown: &[Described], compared: &Compared) -> String {
    let title = "# Duplicates: Code Written More Than Once".to_owned();
    let looked_for = format!(
        "at least {} copies of at least {} tokens in {}",
        compared.settings.min_copies,
        compared.settings.min_tokens,
        plural(compared.files, "file")
    );
    if shown.is_empty() {
        return format!("{title}\n\nNo duplicates: nothing occurs in {looked_for}.");
    }
    let showing = if shown.len() < compared.groups {
        format!(
            "Showing the {} that repeat the most code of {} groups. ",
            shown.len(),
            compared.groups
        )
    } else {
        String::new()
    };
    let footer =
        format!("_{showing}A group is {looked_for}; copies differ only in names and literals._");
    [title]
        .into_iter()
        .chain(
            shown
                .iter()
                .enumerate()
                .map(|(index, described)| section(index + 1, described)),
        )
        .chain([footer])
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The groups as the JSON report.
///
/// invariant: `groupsFound` counts every group and `groups` lists those shown.
pub fn duplicates_report(shown: &[Described], compared: &Compared) -> Value {
    let groups: Vec<Value> = shown
        .iter()
        .map(|described| {
            let copies: Vec<Value> = described
                .group
                .copies
                .iter()
                .map(|copy| {
                    json!({
                        "filePath": copy.file,
                        "startLine": copy.lines.0,
                        "endLine": copy.lines.1,
                    })
                })
                .collect();
            json!({
                "tokens": described.group.tokens,
                "repeatedTokens": described.group.repeated_tokens(),
                "copies": copies,
                "differences": described.differences,
            })
        })
        .collect();
    json!({
        "minTokens": compared.settings.min_tokens,
        "minCopies": compared.settings.min_copies,
        "filesCompared": compared.files,
        "groupsFound": compared.groups,
        "groups": groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duplicates::Occurrence;

    fn described() -> Described {
        let copy = |file: &str| Occurrence {
            file: file.to_owned(),
            lines: (3, 6),
            span: 10..90,
        };
        Described {
            group: Group {
                tokens: 40,
                copies: vec![copy("a.py"), copy("b.py"), copy("c.py")],
            },
            differences: vec![vec![
                "load".to_owned(),
                "read".to_owned(),
                "load".to_owned(),
            ]],
        }
    }

    fn compared(groups: usize) -> Compared {
        Compared {
            files: 12,
            groups,
            settings: Settings::default(),
        }
    }

    #[test]
    fn a_group_lists_its_copies_and_what_they_disagree_on() {
        assert_eq!(
            render_duplicates_markdown(&[described()], &compared(1)),
            "# Duplicates: Code Written More Than Once\n\n\
             ## 1. 3 copies of 40 tokens, differing in 1 name\n\n\
             - `a.py:3-6`\n- `b.py:3-6`\n- `c.py:3-6`\n\n\
             Differs in:\n\n  - `load`, `read`\n\n\
             _A group is at least 3 copies of at least 30 tokens in 12 files; copies differ only \
             in names and literals._"
        );
    }

    #[test]
    fn a_shortened_list_says_how_many_groups_there_are() {
        let report = render_duplicates_markdown(&[described()], &compared(7));

        assert!(report.contains("Showing the 1 that repeat the most code of 7 groups."));
    }

    #[test]
    fn no_group_says_what_was_looked_for() {
        assert_eq!(
            render_duplicates_markdown(&[], &compared(0)),
            "# Duplicates: Code Written More Than Once\n\n\
             No duplicates: nothing occurs in at least 3 copies of at least 30 tokens in 12 files."
        );
    }

    #[test]
    fn the_json_report_counts_every_group_and_lists_those_shown() {
        let report = duplicates_report(&[described()], &compared(7));

        assert_eq!(report["groupsFound"], 7);
        assert_eq!(report["groups"][0]["repeatedTokens"], 80);
        assert_eq!(report["groups"][0]["copies"][1]["filePath"], "b.py");
    }
}
