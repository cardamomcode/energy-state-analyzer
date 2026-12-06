//! # Markdown report
//!
//! The compact report: one table row per scanned file with its additive score and severity
//! counts, and the totals.

use super::{FileResult, SeverityCounts};

/// The compact Markdown report for the given files, in the order given, without a trailing
/// newline.
///
/// invariant: a file without findings has a row too, with a score of zero.
pub fn render_markdown(results: &[FileResult]) -> String {
    let counts: Vec<SeverityCounts> = results
        .iter()
        .map(|result| SeverityCounts::of(&result.violations))
        .collect();
    let clean = counts.iter().filter(|count| count.score() == 0).count();
    let total = SeverityCounts::total(results);
    let plural = if results.len() == 1 { "" } else { "s" };

    let heading = [
        "# Energy State Report".to_owned(),
        String::new(),
        format!(
            "**{} file{plural} scanned** — {clean} with no findings, {} with findings",
            results.len(),
            results.len() - clean
        ),
        String::new(),
        "| File | Score | High | Medium | Low |".to_owned(),
        "| --- | --- | --- | --- | --- |".to_owned(),
    ];
    let rows = results.iter().zip(&counts).map(|(result, count)| {
        format!(
            "| {} | {} | {} | {} | {} |",
            result.file_path,
            count.score(),
            count.high,
            count.medium,
            count.low
        )
    });
    let footer = [
        String::new(),
        format!(
            "**Total score: {}** ({} high, {} medium, {} low)",
            total.score(),
            total.high,
            total.medium,
            total.low
        ),
    ];
    heading
        .into_iter()
        .chain(rows)
        .chain(footer)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::test_support::{file, finding};
    use crate::violation::{Rule, Severity};

    #[test]
    fn every_file_has_a_row_and_the_totals_follow() {
        let results = [
            file("clean.py", vec![]),
            file(
                "a.py",
                vec![
                    finding(Rule::Nesting, Severity::High, "m"),
                    finding(Rule::Magic, Severity::Low, "m"),
                ],
            ),
        ];
        assert_eq!(
            render_markdown(&results),
            "# Energy State Report\n\n**2 files scanned** — 1 with no findings, 1 with findings\n\n| File | Score | High | Medium | Low |\n| --- | --- | --- | --- | --- |\n| clean.py | 0 | 0 | 0 | 0 |\n| a.py | 10 | 1 | 0 | 1 |\n\n**Total score: 10** (1 high, 0 medium, 1 low)"
        );
    }

    #[test]
    fn one_file_is_singular_and_no_file_is_an_empty_table() {
        assert!(render_markdown(&[file("a.py", vec![])]).contains("**1 file scanned**"));
        assert!(
            render_markdown(&[])
                .contains("**0 files scanned** — 0 with no findings, 0 with findings")
        );
    }
}
