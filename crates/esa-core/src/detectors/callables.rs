//! # Callables
//!
//! What the per-callable detectors share: finding every callable of a document in report order,
//! and turning one callable's measure into a finding.

use esa_grammars::Node;

use crate::analyze::Document;
use crate::languages::CallableView;
use crate::options::Thresholds;
use crate::traversal::{Step, children, walk};
use crate::violation::{Hotspot, Rule, Severity, Violation};

/// Every callable of the document, named or anonymous.
///
/// invariant: callables are in source order — one comes before the callables nested in it, and
/// siblings come left to right — so per-callable findings follow source order.
pub fn callables<'tree>(document: &Document<'tree>) -> Vec<CallableView<'tree>> {
    walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node) => Some((document.language.callable_views)(node, document.parsed)),
            Step::Leave(_) => None,
        })
        .flatten()
        .collect()
}

/// One callable's measure for one rule, with the lines that produced it.
pub struct Measure {
    pub value: i64,
    pub hotspots: Vec<Hotspot>,
}

/// How one per-callable rule turns a measure into a finding.
pub struct MeasuredRule {
    pub rule: Rule,
    pub thresholds: Thresholds,
    /// The finding's message for a reported measure.
    pub message: fn(i64) -> String,
}

/// The finding for a measure that exceeds the rule's medium threshold, located at the start of
/// `anchor`; `None` when it does not. Severity is high when it also exceeds the high threshold.
pub fn finding_above(
    document: &Document,
    rule: &MeasuredRule,
    anchor: Node,
    measure: Measure,
) -> Option<Violation> {
    (measure.value > rule.thresholds.medium).then(|| {
        let start = document.parsed.start_of(anchor);
        let severity = if measure.value > rule.thresholds.high {
            Severity::High
        } else {
            Severity::Medium
        };
        Violation {
            line: start.line,
            column: start.column,
            rule: rule.rule,
            severity,
            message: (rule.message)(measure.value),
            hotspots: measure.hotspots,
        }
    })
}
/// The first node of `kind` that is a direct child of `root` or, failing that, of a descendant,
/// trying descendants in source order.
///
/// decision: direct children are tried before descending, because a grammar may place the
/// parameters one level below the definition while most have them directly under it.
pub fn parameters_node<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    walk(root).find_map(|step| match step {
        Step::Enter(node) => children(node)
            .into_iter()
            .find(|child| child.kind() == kind),
        Step::Leave(_) => None,
    })
}
