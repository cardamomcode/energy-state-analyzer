//! # Diff report
//!
//! The additive scores of changed files compared with their scores at a base revision.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::entropy::CodebaseEntropy;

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

    /// The score at the base, or `None` for a new file.
    pub fn base_score(&self) -> Option<usize> {
        self.comparison.base_score()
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

/// The sentence that answers the heading's question: does this PR lower the energy state?
///
/// decision: rises and falls are never added together. A file that gets 10 worse and another that
/// gets 10 better is not a net zero, and 100 points gained over ten files do not make one file
/// that got 1 worse a win either: a rise is a cost in one place, a fall is a debt paid in
/// another, and scores are not on a common scale. When both occur the verdict is "Mixed" and
/// gives both totals.
/// decision: the largest rise is named when there is more than one rise or a fall beside it. It
/// is how concentrated the cost is, which the totals hide. Ties go to the first file.
/// decision: a new file is left out. It has no base to rise from, and its row shows its score.
/// invariant: no entries, and entries that are all new or unchanged, are neither a rise nor a
/// fall. Zero changes is not a win: only a fall alone answers yes.
fn verdict(entries: &[DiffEntry]) -> String {
    let files = |count: usize| format!("{count} file{}", if count == 1 { "" } else { "s" });
    let rises: Vec<&DiffEntry> = entries.iter().filter(|entry| entry.is_worsened()).collect();
    let falls: Vec<&DiffEntry> = entries
        .iter()
        .filter(|entry| matches!(entry.comparison, Comparison::Improved(_)))
        .collect();
    let risen: i64 = rises.iter().map(|entry| entry.delta()).sum();
    let fallen: i64 = falls.iter().map(|entry| -entry.delta()).sum();
    let largest = rises
        .iter()
        .rev()
        .max_by_key(|entry| entry.delta())
        .map(|entry| {
            format!(
                " The largest rise is `{}` (+{}).",
                entry.file_path,
                entry.delta()
            )
        })
        .unwrap_or_default();
    match (rises.len(), falls.len()) {
        _ if entries.is_empty() => {
            "No analyzable source files changed, so this PR neither raises nor lowers the energy state.".to_owned()
        }
        (0, 0) => "**Unchanged:** no changed file scores higher or lower than on the base.".to_owned(),
        (0, fell) => format!(
            "**Yes: this PR lowers the energy state by {fallen}** across {}.",
            files(fell)
        ),
        (1, 0) => format!("**No: this PR raises the energy state by {risen}** in 1 file."),
        (rose, 0) => format!(
            "**No: this PR raises the energy state by {risen}** across {}.{largest}",
            files(rose)
        ),
        (rose, fell) => format!(
            "**Mixed:** +{risen} in {}, -{fallen} in {}.{largest}",
            files(rose),
            files(fell)
        ),
    }
}

/// The comparison as a Markdown verdict, table and tallies, without a trailing newline.
///
/// invariant: a new file shows a dash for its base score and its delta, and a rise is written
/// with a plus sign. No entries give the verdict alone: a table with no rows says nothing.
/// invariant: the codebase's entropy, when it is known, is the last line, so with no entries it
/// is the only thing under the verdict.
pub fn render_diff_markdown(
    entries: &[DiffEntry],
    base_ref: &str,
    entropy: Option<CodebaseEntropy>,
) -> String {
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
    let title = format!("# Does this PR Lower the Energy State? Diff vs `{base_ref}`");
    let entropy_lines: Vec<String> = entropy
        .map(|entropy| vec![String::new(), entropy.sentence()])
        .unwrap_or_default();
    if entries.is_empty() {
        return [title, String::new(), verdict(entries)]
            .into_iter()
            .chain(entropy_lines)
            .collect::<Vec<_>>()
            .join("\n");
    }
    let heading = [
        title,
        String::new(),
        verdict(entries),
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
        .chain(entropy_lines)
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
            render_diff_markdown(&sample(), "origin/main", None),
            "# Does this PR Lower the Energy State? Diff vs `origin/main`\n\n**Mixed:** +23 in 1 file, -6 in 1 file. The largest rise is `up.py` (+23).\n\n| File | Base | Head | Δ | Status |\n| --- | --- | --- | --- | --- |\n| down.py | 6 | 0 | -6 | 🟢 improved |\n| up.py | 1 | 24 | +23 | 🔴 worsened |\n| new.py | — | 0 | — | 🆕 new |\n| same.py | 3 | 3 | 0 | ⚪ unchanged |\n\n_4 files changed, 1 worsened, 1 improved, 1 new._"
        );
    }

    fn entry(file_path: &str, head_score: usize, comparison: Comparison) -> DiffEntry {
        DiffEntry {
            file_path: file_path.to_owned(),
            head_score,
            comparison,
        }
    }

    #[test]
    fn no_entries_give_a_sentence_and_no_table() {
        assert_eq!(
            render_diff_markdown(&[], "main", None),
            "# Does this PR Lower the Energy State? Diff vs `main`\n\nNo analyzable source files changed, so this PR neither raises nor lowers the energy state."
        );
    }

    #[test]
    fn rises_and_falls_are_never_added_together_and_a_mix_gives_both_totals() {
        let ten_each = [
            entry("a.py", 0, Comparison::Improved(10)),
            entry("b.py", 10, Comparison::Worsened(0)),
        ];
        assert_eq!(
            verdict(&ten_each),
            "**Mixed:** +10 in 1 file, -10 in 1 file. The largest rise is `b.py` (+10)."
        );
        let mut spread: Vec<DiffEntry> = (0..10)
            .map(|index| entry(&format!("f{index}.py"), 0, Comparison::Improved(10)))
            .collect();
        spread.push(entry("g.py", 1, Comparison::Worsened(0)));
        assert_eq!(
            verdict(&spread),
            "**Mixed:** +1 in 1 file, -100 in 10 files. The largest rise is `g.py` (+1)."
        );
    }

    #[test]
    fn the_largest_rise_is_named_for_several_rises_and_the_first_wins_a_tie() {
        let rises = [
            entry("a.py", 3, Comparison::Worsened(0)),
            entry("b.py", 5, Comparison::Worsened(0)),
            entry("c.py", 5, Comparison::Worsened(0)),
        ];
        assert_eq!(
            verdict(&rises),
            "**No: this PR raises the energy state by 13** across 3 files. The largest rise is `b.py` (+5)."
        );
        assert_eq!(
            verdict(&rises[..1]),
            "**No: this PR raises the energy state by 3** in 1 file."
        );
    }

    #[test]
    fn only_a_fall_answers_yes_and_no_change_is_not_a_win() {
        let falls = [
            entry("a.py", 0, Comparison::Improved(4)),
            entry("b.py", 1, Comparison::Improved(6)),
            entry("c.py", 3, Comparison::New),
        ];
        assert_eq!(
            verdict(&falls),
            "**Yes: this PR lowers the energy state by 9** across 2 files."
        );
        let still = [
            entry("a.py", 3, Comparison::Unchanged(3)),
            entry("b.py", 5, Comparison::New),
        ];
        assert_eq!(
            verdict(&still),
            "**Unchanged:** no changed file scores higher or lower than on the base."
        );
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

    #[test]
    fn the_total_is_the_last_line_and_the_only_one_under_a_verdict_with_no_entries() {
        let sample = CodebaseEntropy {
            base: 5,
            head: 5,
            files: 312,
        };
        assert!(render_diff_markdown(&[], "main", Some(sample)).ends_with(
            "energy state.\n\n**Codebase entropy: 5** across 312 files, unchanged by this PR."
        ));
        let entries = [DiffEntry {
            file_path: "a.py".to_owned(),
            head_score: 0,
            comparison: Comparison::Improved(5),
        }];
        let lower = CodebaseEntropy { base: 10, ..sample };
        assert!(
            render_diff_markdown(&entries, "main", Some(lower)).ends_with(
                "0 new._\n\n**Codebase entropy: 5** across 312 files, 5 fewer with this PR."
            )
        );
    }
}
