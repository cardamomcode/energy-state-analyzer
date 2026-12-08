//! # Nesting
//!
//! Reports control-flow nodes that sit inside more enclosing control-flow nodes than the configured
//! threshold allows.

use crate::analyze::Document;
use crate::traversal::{Step, walk};
use crate::violation::{Rule, Severity, Violation};

/// Report every control node whose depth, the number of control nodes enclosing it, exceeds the
/// medium threshold; severity is high when the depth also exceeds the high threshold.
///
/// invariant: findings are in source order — a control node reports before the control nodes
/// nested in it, and siblings report left to right.
/// invariant: the depth compared is the node's incoming depth, so the outermost control node has
/// depth 0 and the default medium threshold of 3 first reports the fifth level.
pub fn nesting(document: &Document) -> Vec<Violation> {
    let thresholds = document.options.nesting;
    let is_control = |kind: &str| document.language.nesting_control_kinds.contains(&kind);
    let mut depth: i64 = 0;
    let mut findings = Vec::new();

    for step in walk(document.parsed.tree().root_node()) {
        match step {
            Step::Enter(node) if is_control(node.kind()) => {
                if depth > thresholds.medium {
                    let start = document.parsed.start_of(node);
                    let severity = if depth > thresholds.high {
                        Severity::High
                    } else {
                        Severity::Medium
                    };
                    findings.push(Violation {
                        line: start.line,
                        column: start.column,
                        rule: Rule::Nesting,
                        severity,
                        message: format!("Excessive nesting depth: {depth}. Consider extracting."),
                        hotspots: Vec::new(),
                        measure: Some(depth),
                    });
                }
                depth += 1;
            }
            Step::Leave(node) if is_control(node.kind()) => depth -= 1,
            Step::Enter(_) | Step::Leave(_) => {}
        }
    }
    findings
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::languages::adapter_for;
    use crate::options::{Options, Thresholds};

    fn findings(source: &str, options: &Options) -> Vec<(usize, usize, Severity, String)> {
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        let language = adapter_for(Grammar::Python);
        nesting(&Document {
            file_name: "module.py",
            source,
            parsed: &parsed,
            language,
            options,
        })
        .into_iter()
        .map(|finding| {
            (
                finding.line,
                finding.column,
                finding.severity,
                finding.message,
            )
        })
        .collect()
    }

    /// `levels` nested `if` statements, one per line, each indented one space further.
    fn nested_ifs(levels: usize) -> String {
        let lines: Vec<String> = (0..levels)
            .map(|level| format!("{}if x:", " ".repeat(level)))
            .collect();
        format!("{}\n{}pass\n", lines.join("\n"), " ".repeat(levels))
    }

    #[test]
    fn nothing_is_reported_up_to_the_medium_threshold() {
        assert_eq!(findings(&nested_ifs(4), &Options::default()), []);
    }

    #[test]
    fn deeper_levels_report_in_source_order_and_escalate_past_the_high_threshold() {
        let reported = findings(&nested_ifs(7), &Options::default());

        assert_eq!(
            reported,
            [
                (
                    4,
                    4,
                    Severity::Medium,
                    "Excessive nesting depth: 4. Consider extracting.".to_owned()
                ),
                (
                    5,
                    5,
                    Severity::Medium,
                    "Excessive nesting depth: 5. Consider extracting.".to_owned()
                ),
                (
                    6,
                    6,
                    Severity::High,
                    "Excessive nesting depth: 6. Consider extracting.".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn depth_falls_again_after_a_nested_block_ends() {
        let source = format!("{}if y:\n pass\n", nested_ifs(5));
        let reported = findings(&source, &Options::default());

        assert_eq!(
            reported.len(),
            1,
            "the trailing top-level `if` is at depth 0"
        );
    }

    #[test]
    fn thresholds_come_from_the_options() {
        let strict = Options {
            nesting: Thresholds { medium: 0, high: 1 },
            ..Options::default()
        };
        let severities: Vec<Severity> = findings(&nested_ifs(3), &strict)
            .into_iter()
            .map(|f| f.2)
            .collect();

        assert_eq!(severities, [Severity::Medium, Severity::High]);
    }
}
