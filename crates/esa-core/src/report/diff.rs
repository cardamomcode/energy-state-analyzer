//! # Diff report
//!
//! The additive scores of changed files compared with their scores at a base revision.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// A file's path as reported and its additive score at one revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileScore {
    pub file_path: String,
    pub score: usize,
}

/// How a file's score at the head compares with its score at the base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    /// The file has no base version.
    New,
    /// The base score, which the head score is below.
    Improved(usize),
    /// The base score, which the head score is above.
    Worsened(usize),
    /// The base score, which the head score equals.
    Unchanged(usize),
}

impl Comparison {
    fn base_score(self) -> Option<usize> {
        match self {
            Self::New => None,
            Self::Improved(base) | Self::Worsened(base) | Self::Unchanged(base) => Some(base),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Improved(_) => "improved",
            Self::Worsened(_) => "worsened",
            Self::Unchanged(_) => "unchanged",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::New => "🆕",
            Self::Improved(_) => "🟢",
            Self::Worsened(_) => "🔴",
            Self::Unchanged(_) => "⚪",
        }
    }
}

/// One head file with its comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    pub file_path: String,
    pub head_score: usize,
    pub comparison: Comparison,
}

impl DiffEntry {
    /// Head minus base, or the head score for a new file.
    fn delta(&self) -> i64 {
        self.head_score as i64 - self.comparison.base_score().unwrap_or(0) as i64
    }

    pub fn is_worsened(&self) -> bool {
        matches!(self.comparison, Comparison::Worsened(_))
    }
}

/// Each head file compared with the base score of the same path, in head order.
///
/// invariant: a file without a base score is new, even with a score of zero. A base file without
/// a head file is left out: a deleted file has no row.
/// invariant: when a path has several base scores, the last one counts.
pub fn diff_entries(bases: &[FileScore], heads: &[FileScore]) -> Vec<DiffEntry> {
    let base_scores: BTreeMap<&str, usize> = bases
        .iter()
        .map(|base| (base.file_path.as_str(), base.score))
        .collect();
    heads
        .iter()
        .map(|head| {
            let comparison = match base_scores.get(head.file_path.as_str()).copied() {
                None => Comparison::New,
                Some(base) if head.score < base => Comparison::Improved(base),
                Some(base) if head.score > base => Comparison::Worsened(base),
                Some(base) => Comparison::Unchanged(base),
            };
            DiffEntry {
                file_path: head.file_path.clone(),
                head_score: head.score,
                comparison,
            }
        })
        .collect()
}

/// The comparison as a Markdown table with its tallies, without a trailing newline.
///
/// invariant: a new file shows a dash for its base score and its delta, and a rise is written
/// with a plus sign. No entries still give a table and zero tallies.
pub fn render_diff_markdown(entries: &[DiffEntry], base_ref: &str) -> String {
    const ABSENT: &str = "—";
    let rows = entries.iter().map(|entry| {
        let (base, delta) = match entry.comparison.base_score() {
            None => (ABSENT.to_owned(), ABSENT.to_owned()),
            Some(base) => {
                let delta = entry.delta();
                let sign = if delta > 0 { "+" } else { "" };
                (base.to_string(), format!("{sign}{delta}"))
            }
        };
        format!(
            "| {} | {base} | {} | {delta} | {} {} |",
            entry.file_path,
            entry.head_score,
            entry.comparison.icon(),
            entry.comparison.name()
        )
    });
    let tally = |is_kind: fn(&Comparison) -> bool| {
        entries
            .iter()
            .filter(|entry| is_kind(&entry.comparison))
            .count()
    };
    let plural = if entries.len() == 1 { "" } else { "s" };
    let heading = [
        format!("# Does this PR Lower the Energy State? Diff vs `{base_ref}`"),
        String::new(),
        "| File | Base | Head | Δ | Status |".to_owned(),
        "| --- | --- | --- | --- | --- |".to_owned(),
    ];
    let footer = [
        String::new(),
        format!(
            "_{} file{plural} changed, {} worsened, {} improved, {} new._",
            entries.len(),
            tally(|comparison| matches!(comparison, Comparison::Worsened(_))),
            tally(|comparison| matches!(comparison, Comparison::Improved(_))),
            tally(|comparison| matches!(comparison, Comparison::New))
        ),
    ];
    heading
        .into_iter()
        .chain(rows)
        .chain(footer)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The comparison as the published JSON list, one object per head file.
///
/// invariant: a new file has no `baseScore` key at all; the key is not present with a null
/// value.
pub fn diff_report(entries: &[DiffEntry]) -> Value {
    let rows = entries.iter().map(|entry| {
        let mut row = Map::new();
        row.insert("filePath".to_owned(), json!(entry.file_path));
        if let Some(base) = entry.comparison.base_score() {
            row.insert("baseScore".to_owned(), json!(base));
        }
        row.insert("headScore".to_owned(), json!(entry.head_score));
        row.insert("delta".to_owned(), json!(entry.delta()));
        row.insert("status".to_owned(), json!(entry.comparison.name()));
        Value::Object(row)
    });
    Value::Array(rows.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scores(pairs: &[(&str, usize)]) -> Vec<FileScore> {
        pairs
            .iter()
            .map(|(file_path, score)| FileScore {
                file_path: (*file_path).to_owned(),
                score: *score,
            })
            .collect()
    }

    fn sample() -> Vec<DiffEntry> {
        diff_entries(
            &scores(&[
                ("up.py", 1),
                ("down.py", 6),
                ("same.py", 3),
                ("deleted.py", 9),
            ]),
            &scores(&[("down.py", 0), ("up.py", 24), ("new.py", 0), ("same.py", 3)]),
        )
    }

    #[test]
    fn head_files_are_compared_by_path_in_head_order_and_deleted_files_have_no_row() {
        let compared: Vec<(String, Comparison)> = sample()
            .into_iter()
            .map(|entry| (entry.file_path, entry.comparison))
            .collect();
        assert_eq!(
            compared,
            [
                ("down.py".to_owned(), Comparison::Improved(6)),
                ("up.py".to_owned(), Comparison::Worsened(1)),
                ("new.py".to_owned(), Comparison::New),
                ("same.py".to_owned(), Comparison::Unchanged(3)),
            ]
        );
    }

    #[test]
    fn the_table_shows_signed_deltas_and_dashes_for_a_new_file() {
        assert_eq!(
            render_diff_markdown(&sample(), "origin/main"),
            "# Does this PR Lower the Energy State? Diff vs `origin/main`\n\n| File | Base | Head | Δ | Status |\n| --- | --- | --- | --- | --- |\n| down.py | 6 | 0 | -6 | 🟢 improved |\n| up.py | 1 | 24 | +23 | 🔴 worsened |\n| new.py | — | 0 | — | 🆕 new |\n| same.py | 3 | 3 | 0 | ⚪ unchanged |\n\n_4 files changed, 1 worsened, 1 improved, 1 new._"
        );
        assert!(render_diff_markdown(&[], "main").ends_with(
            "| --- | --- | --- | --- | --- |\n\n_0 files changed, 0 worsened, 0 improved, 0 new._"
        ));
    }

    #[test]
    fn the_json_row_of_a_new_file_has_no_base_score_key() {
        let rows = diff_report(&sample());
        assert_eq!(
            serde_json::to_string(&rows[1]).unwrap(),
            r#"{"filePath":"up.py","baseScore":1,"headScore":24,"delta":23,"status":"worsened"}"#
        );
        assert_eq!(
            serde_json::to_string(&rows[2]).unwrap(),
            r#"{"filePath":"new.py","headScore":0,"delta":0,"status":"new"}"#
        );
    }

    #[test]
    fn the_last_base_score_of_a_path_counts() {
        let entries = diff_entries(
            &scores(&[("a.py", 1), ("a.py", 5)]),
            &scores(&[("a.py", 3)]),
        );
        assert_eq!(entries[0].comparison, Comparison::Improved(5));
    }
}
