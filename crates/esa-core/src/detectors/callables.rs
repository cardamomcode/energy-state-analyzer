//! # Callables
//!
//! What the per-callable detectors share: finding every callable of a document in report order,
//! and turning one callable's measure into a finding.

use esa_grammars::Node;

use crate::analyze::Document;
use crate::languages::{CallableRole, CallableView, FunctionHead, LanguageAdapter};
use crate::options::Thresholds;
use crate::traversal::{Step, walk};
use crate::violation::{Hotspot, Rule, Severity, Violation};

/// Every callable of the document, named or anonymous.
///
/// invariant: callables are in source order — one comes before the callables nested in it, and
/// siblings come left to right — so per-callable findings follow source order.
/// invariant: the further clauses of a function are merged into its first, which a finding is
/// reported at; see `CallableView::absorb`.
pub fn callables<'tree>(document: &Document<'tree>) -> Vec<CallableView<'tree>> {
    let mut merged: Vec<CallableView<'tree>> = Vec::new();
    for view in walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node) => Some((document.language.callable_views)(node, document.parsed)),
            Step::Leave(_) => None,
        })
        .flatten()
    {
        let function = merged
            .iter_mut()
            .rev()
            .find(|earlier| earlier.role == CallableRole::NamedDefinition);
        match (view.continues, function) {
            (true, Some(first)) => first.absorb(view),
            _ => merged.push(view),
        }
    }
    merged
}

/// Whether a node is a callable of the document, named or anonymous.
pub fn has_callable_view(document: &Document, node: Node) -> bool {
    !(document.language.callable_views)(node, document.parsed).is_empty()
}

/// Every named function definition of the document, nested ones included.
///
/// invariant: definitions are in source order; one comes before the definitions nested in it.
pub fn function_definitions<'tree>(document: &Document<'tree>) -> Vec<Node<'tree>> {
    walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node)
                if node.is_named() && (document.language.is_function_definition)(node) =>
            {
                Some(node)
            }
            _ => None,
        })
        .collect()
}

/// The logical function of every named definition: a definition has one, and a grammar that
/// merges mutually recursive functions into one node yields several.
pub fn function_heads<'tree>(document: &Document<'tree>) -> Vec<FunctionHead<'tree>> {
    function_definitions(document)
        .into_iter()
        .flat_map(|definition| (document.language.function_heads)(definition))
        .collect()
}

/// The nodes of one function's body in source order, without the definitions nested in it.
///
/// invariant: a nested function definition and everything below it belong to that function only.
/// It is analyzed as a function of its own, so what is inside it is never counted twice. An
/// anonymous callable is not a definition; its nodes belong to the function that holds it.
pub fn own_nodes<'tree>(document: &Document, body: Node<'tree>) -> Vec<Node<'tree>> {
    let mut nodes = Vec::new();
    let mut walker = walk(body);
    while let Some(step) = walker.next() {
        let Step::Enter(node) = step else { continue };
        if node != body && (document.language.is_function_definition)(node) {
            walker.skip_children();
        } else {
            nodes.push(node);
        }
    }
    nodes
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
    /// The finding's message for a reported measure, in the document's language.
    pub message: fn(i64, &LanguageAdapter) -> String,
}

/// The finding for a measure that exceeds the rule's medium threshold, located at the start of
/// `anchor`; `None` when it does not. Severity is high when it also exceeds the high threshold.
pub fn finding_above(
    document: &Document,
    rule: &MeasuredRule,
    anchor: Node,
    measure: Measure,
) -> Option<Violation> {
    (measure.value > rule.thresholds.medium).then(|| Violation {
        hotspots: measure.hotspots,
        ..Violation::new(
            rule.rule,
            Severity::high_over(measure.value, rule.thresholds.high),
            document.parsed.start_of(anchor),
            (rule.message)(measure.value, document.language),
        )
        .with_measure(measure.value)
    })
}
