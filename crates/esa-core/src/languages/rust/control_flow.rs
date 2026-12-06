//! # Rust control flow
//!
//! What the Rust adapter knows about control flow: the outcomes of a `match`, the cognitive role
//! of a node, and the short-circuit operators.

use esa_grammars::{Node, ParsedSource};

use crate::languages::cognitive_syntax::classify;
use crate::languages::{BooleanOperator, CognitiveIncrement, CognitiveStructure};
use crate::traversal::named_children;

pub const IF_EXPRESSION: &str = "if_expression";
pub const FOR_EXPRESSION: &str = "for_expression";
pub const WHILE_EXPRESSION: &str = "while_expression";
pub const LOOP_EXPRESSION: &str = "loop_expression";
pub const MATCH_EXPRESSION: &str = "match_expression";
const BODY: &str = "body";

/// A `match` has one outcome per arm.
///
/// invariant: a `match` that compiles is exhaustive, so there is no unmatched path to add.
pub fn cyclomatic_branch_count(node: Node, _parsed: &ParsedSource) -> Option<usize> {
    if node.kind() != MATCH_EXPRESSION {
        return None;
    }
    let arms = node
        .child_by_field_name(BODY)
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|child| child.kind() == "match_arm")
        .count();
    Some(arms)
}

/// A `match` is one structure whose arms are a level deeper; the rest is shared syntax.
pub fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 4] = [
        IF_EXPRESSION,
        FOR_EXPRESSION,
        WHILE_EXPRESSION,
        LOOP_EXPRESSION,
    ];
    if node.kind() == MATCH_EXPRESSION {
        let arms = node.child_by_field_name(BODY).into_iter().collect();
        return Some(CognitiveStructure::Flow(
            CognitiveIncrement::Structural,
            arms,
        ));
    }
    classify(&DECISIONS, node, parsed)
}

pub fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    if node.kind() != "binary_expression" {
        return None;
    }
    match node.child_by_field_name("operator")?.kind() {
        "&&" => Some(BooleanOperator::And),
        "||" => Some(BooleanOperator::Or),
        _ => None,
    }
}
