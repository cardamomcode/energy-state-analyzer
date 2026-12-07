//! # Compare
//!
//! Comparison of the golden snapshot of a case with the snapshot of a fresh run, and the text that
//! reports the result. Pure: both snapshots are already in memory.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use similar::TextDiff;

use crate::path::RelativePath;
use crate::snapshot::Snapshot;

/// Longest diff printed for one document; a longer one ends with a note of how much was cut.
const MAX_DIFF_LINES: usize = 60;

/// Group label for documents that describe the run rather than one scanned file.
const RUN_GROUP: &str = "(run)";

/// One way a fresh run departs from the golden snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// The golden snapshot has this document; the run did not produce it.
    Missing(String),
    /// The run produced this document; the golden snapshot does not have it.
    Unexpected(String),
    /// Both have the document with different text; `diff` is a unified diff from golden to run.
    Different { document: String, diff: String },
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(document) => write!(f, "  missing     {document}"),
            Self::Unexpected(document) => write!(f, "  unexpected  {document}"),
            Self::Different { document, diff } => write!(f, "  different   {document}\n{diff}"),
        }
    }
}

/// Every departure of `actual` from `expected`, in document-name order.
pub fn compare(expected: &Snapshot, actual: &Snapshot) -> Vec<Mismatch> {
    document_names(expected, actual)
        .into_iter()
        .filter_map(|name| match (expected.get(name), actual.get(name)) {
            (Some(golden), Some(fresh)) if golden == fresh => None,
            (Some(golden), Some(fresh)) => Some(Mismatch::Different {
                document: name.clone(),
                diff: unified_diff(&Versions { golden, fresh }),
            }),
            (Some(_), None) => Some(Mismatch::Missing(name.clone())),
            (None, Some(_)) => Some(Mismatch::Unexpected(name.clone())),
            (None, None) => None,
        })
        .collect()
}

/// The documents of `snapshot` that belong to files under `directory`.
///
/// invariant: run-level documents are never included — a run narrowed to one directory has
/// different totals by construction, so they cannot be compared with the full run's.
pub fn under(snapshot: &Snapshot, directory: &RelativePath) -> Snapshot {
    let prefix = format!("{}/", directory.as_str().trim_end_matches('/'));
    snapshot
        .iter()
        .filter(|(name, _)| name.starts_with(&prefix))
        .map(|(name, text)| (name.clone(), text.clone()))
        .collect()
}

/// How many documents of one group agree between the golden snapshot and the run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub matching: usize,
    pub total: usize,
}

/// Agreement per top-level directory of the corpus, which for the fixture corpus is per language.
pub fn tally(expected: &Snapshot, actual: &Snapshot) -> BTreeMap<String, Tally> {
    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    for name in document_names(expected, actual) {
        let group = name.split_once('/').map_or(RUN_GROUP, |(first, _)| first);
        let entry = groups.entry(group.to_owned()).or_default();
        entry.total += 1;
        if expected.get(name) == actual.get(name) {
            entry.matching += 1;
        }
    }
    groups
}

/// The report for one case: a single line when the run matches, otherwise the per-group tally
/// followed by every mismatch.
pub fn report(case: &str, expected: &Snapshot, actual: &Snapshot) -> String {
    let mismatches = compare(expected, actual);
    let total = document_names(expected, actual).len();
    if mismatches.is_empty() {
        let verb = if total == 1 { "matches" } else { "match" };
        return format!("{case}: {} {verb}", document_count(total));
    }

    let groups = tally(expected, actual);
    let width = groups.keys().map(String::len).max().unwrap_or(0);
    let tally_lines = groups
        .iter()
        .map(|(group, tally)| format!("  {group:<width$}  {}/{}", tally.matching, tally.total));
    let mismatch_lines = mismatches.iter().map(Mismatch::to_string);

    std::iter::once(format!(
        "{case}: {} of {total} documents differ",
        mismatches.len()
    ))
    .chain(tally_lines)
    .chain(mismatch_lines)
    .collect::<Vec<_>>()
    .join("\n")
}

/// A document count as words: "1 document", "2 documents".
pub fn document_count(count: usize) -> String {
    let noun = if count == 1 { "document" } else { "documents" };
    format!("{count} {noun}")
}

fn document_names<'a>(expected: &'a Snapshot, actual: &'a Snapshot) -> BTreeSet<&'a String> {
    expected.keys().chain(actual.keys()).collect()
}

/// The recorded text of a document and the text a run produced for it.
struct Versions<'a> {
    golden: &'a str,
    fresh: &'a str,
}

fn unified_diff(versions: &Versions) -> String {
    let diff = TextDiff::from_lines(versions.golden, versions.fresh)
        .unified_diff()
        .context_radius(2)
        .header("golden", "run")
        .to_string();
    let lines: Vec<&str> = diff.lines().collect();
    match lines.len().checked_sub(MAX_DIFF_LINES) {
        Some(cut) if cut > 0 => {
            format!(
                "{}\n... {cut} more diff lines",
                lines[..MAX_DIFF_LINES].join("\n")
            )
        }
        _ => lines.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(documents: &[(&str, &str)]) -> Snapshot {
        documents
            .iter()
            .map(|(name, text)| (name.to_string(), text.to_string()))
            .collect()
    }

    #[test]
    fn equal_snapshots_have_no_mismatch() {
        let golden = snapshot(&[("_run.json", "{}\n"), ("python/a.py.json", "a\n")]);
        assert_eq!(compare(&golden, &golden.clone()), vec![]);
        assert_eq!(
            report("fixtures", &golden, &golden),
            "fixtures: 2 documents match"
        );
    }

    #[test]
    fn each_kind_of_departure_is_reported_once() {
        let golden = snapshot(&[
            ("python/gone.py.json", "x\n"),
            ("python/same.py.json", "s\n"),
            ("rust/a.rs.json", "1\n"),
        ]);
        let fresh = snapshot(&[
            ("python/new.py.json", "y\n"),
            ("python/same.py.json", "s\n"),
            ("rust/a.rs.json", "2\n"),
        ]);

        let mismatches = compare(&golden, &fresh);

        assert_eq!(
            mismatches[0],
            Mismatch::Missing("python/gone.py.json".to_owned())
        );
        assert_eq!(
            mismatches[1],
            Mismatch::Unexpected("python/new.py.json".to_owned())
        );
        assert!(
            matches!(&mismatches[2], Mismatch::Different { document, diff }
            if document == "rust/a.rs.json" && diff.contains("-1") && diff.contains("+2"))
        );
        assert_eq!(mismatches.len(), 3);
    }

    #[test]
    fn the_tally_counts_agreement_per_top_level_directory() {
        let golden = snapshot(&[
            ("_run.json", "r\n"),
            ("python/a.py.json", "a\n"),
            ("python/b.py.json", "b\n"),
        ]);
        let fresh = snapshot(&[
            ("_run.json", "r\n"),
            ("python/a.py.json", "a\n"),
            ("python/b.py.json", "B\n"),
        ]);

        let groups = tally(&golden, &fresh);

        assert_eq!(
            groups["(run)"],
            Tally {
                matching: 1,
                total: 1
            }
        );
        assert_eq!(
            groups["python"],
            Tally {
                matching: 1,
                total: 2
            }
        );
        assert!(
            report("fixtures", &golden, &fresh).starts_with("fixtures: 1 of 3 documents differ\n")
        );
    }

    #[test]
    fn narrowing_keeps_only_documents_below_the_directory() {
        let all = snapshot(&[
            ("_run.json", "r"),
            ("python/a.py.json", "a"),
            ("python3/b.py.json", "b"),
        ]);
        let python = RelativePath::try_from("python/").unwrap();

        assert_eq!(under(&all, &python), snapshot(&[("python/a.py.json", "a")]));
    }

    #[test]
    fn a_long_diff_is_cut_with_a_note() {
        let golden: String = (0..500).map(|n| format!("line {n}\n")).collect();
        let fresh: String = (0..500).map(|n| format!("changed {n}\n")).collect();

        let diff = unified_diff(&Versions {
            golden: &golden,
            fresh: &fresh,
        });

        assert_eq!(diff.lines().count(), MAX_DIFF_LINES + 1);
        assert!(diff.ends_with("more diff lines"));
    }
}
