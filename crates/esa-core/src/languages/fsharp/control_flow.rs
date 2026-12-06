//! # F# control flow
//!
//! What the F# adapter knows about decisions: the short-circuit operators, the outcomes of a
//! `match`, the branches of an else-if chain, and the cognitive role of a node.

use esa_grammars::{Node, ParsedSource};

use super::expressions::{INFIX_EXPRESSION, MATCH_EXPRESSION, operator_of};
use crate::languages::cognitive_syntax::classify;
use crate::languages::{BooleanOperator, CognitiveStructure};
use crate::traversal::{children, named_children};

pub const IF_EXPRESSION: &str = "if_expression";
pub const ELIF_EXPRESSION: &str = "elif_expression";
pub const FOR_EXPRESSION: &str = "for_expression";
pub const WHILE_EXPRESSION: &str = "while_expression";
pub const TRY_EXPRESSION: &str = "try_expression";
const RULE: &str = "rule";
/// How a rule that matches anything is written; with one, a `match` has no unmatched path.
const FALLBACK_RULE: &str = "_ ->";

/// Every construct that branches or nests. A `try` nests and is a decision for cyclomatic
/// complexity.
pub const CONTROL_KINDS: [&str; 6] = [
    IF_EXPRESSION,
    ELIF_EXPRESSION,
    FOR_EXPRESSION,
    WHILE_EXPRESSION,
    TRY_EXPRESSION,
    MATCH_EXPRESSION,
];

pub fn boolean_operator(node: Node, parsed: &ParsedSource) -> Option<BooleanOperator> {
    if node.kind() != INFIX_EXPRESSION {
        return None;
    }
    match parsed.text_of(operator_of(node)?).as_str() {
        "&&" => Some(BooleanOperator::And),
        "||" => Some(BooleanOperator::Or),
        _ => None,
    }
}

/// The cognitive role of a node. A `try` is not a decision here, though it nests.
pub fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 5] = [
        IF_EXPRESSION,
        ELIF_EXPRESSION,
        FOR_EXPRESSION,
        WHILE_EXPRESSION,
        MATCH_EXPRESSION,
    ];
    classify(&DECISIONS, node, parsed)
}

/// A `match` has one outcome per rule, plus the unmatched path unless some rule's text contains
/// `_ ->`.
pub fn cyclomatic_branch_count(node: Node, parsed: &ParsedSource) -> Option<usize> {
    if node.kind() != MATCH_EXPRESSION {
        return None;
    }
    let rules: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind() == RULE)
        .collect();
    let has_fallback = rules
        .iter()
        .any(|rule| parsed.text_of(*rule).contains(FALLBACK_RULE));
    Some(rules.len() + usize::from(!has_fallback))
}

/// The `elif` branches of a conditional, which are its direct children.
pub fn else_if_branches(node: Node) -> Vec<Node> {
    children(node)
        .into_iter()
        .filter(|child| child.kind() == ELIF_EXPRESSION)
        .collect()
}
