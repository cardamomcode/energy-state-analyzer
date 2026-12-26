//! # F# control flow
//!
//! What the F# adapter knows about decisions: the short-circuit operators, the outcomes of a
//! `match`, the branches of an else-if chain, and the cognitive role of a node.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::expressions::{INFIX_EXPRESSION, MATCH_EXPRESSION, operator_of};
use crate::languages::cognitive_syntax::classify;

use crate::languages::{Arm, ArmSyntax, BooleanOperator, CognitiveStructure, Dispatch};
use crate::traversal::{children, named_children};

pub const IF_EXPRESSION: &str = "if_expression";
pub const ELIF_EXPRESSION: &str = "elif_expression";
pub const FOR_EXPRESSION: &str = "for_expression";
pub const WHILE_EXPRESSION: &str = "while_expression";
pub const TRY_EXPRESSION: &str = "try_expression";
const RULE: &str = "rule";
/// How a rule that matches anything is written; with one, a `match` has no unmatched path.
const WILDCARD_PATTERN: &str = "wildcard_pattern";
const IDENTIFIER_PATTERN: &str = "identifier_pattern";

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
    if node.kind_name() != INFIX_EXPRESSION {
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

/// Whether text is one identifier that starts with a lowercase letter or an underscore.
fn is_variable_name(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_lowercase() || first == '_')
        && characters
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '\''))
}

/// Whether a rule catches whatever the rules before it did not: a wildcard or a variable as
/// its whole pattern, and no guard.
///
/// decision: an identifier pattern is a variable when it starts with a lowercase letter, the
/// convention the compiler itself warns by. `None` and other union cases are capitalized, and the
/// grammar gives both the same node.
/// decision: a guarded rule (`| _ when ready ->`) can fail, so it is not a fallback.
fn is_fallback_rule(rule: Node, parsed: &ParsedSource) -> bool {
    rule.child_by_field_name("guard").is_none()
        && rule
            .child_by_field_name("pattern")
            .is_some_and(|pattern| match pattern.kind_name() {
                WILDCARD_PATTERN => true,
                IDENTIFIER_PATTERN => is_variable_name(&parsed.text_of(pattern)),
                _ => false,
            })
}

/// What makes the body of a rule one step or several: a `let` with what follows it and a
/// sequence of expressions are several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["paren_expression", "begin_end_expression"],
    terminators: &[],
    steps: &["declaration_expression", "sequential_expression"],
    chains: &["declaration_expression", "sequential_expression"],
};

/// The rules of a `match`: a rule is guarded when it has a `when`, and its body is its block.
/// An input can match none unless a fallback rule catches it.
///
/// invariant: the fallback is read from each rule's pattern, so a `_ ->` in a nested lambda or
/// a nested `match` in a rule's body does not count.
pub fn dispatch<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != MATCH_EXPRESSION {
        return None;
    }
    let rules: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind_name() == RULE)
        .collect();
    let has_fallback = rules.iter().any(|rule| is_fallback_rule(*rule, parsed));
    let arms = rules
        .into_iter()
        .map(|rule| Arm {
            guarded: rule.child_by_field_name("guard").is_some(),
            body: rule.child_by_field_name("block").into_iter().collect(),
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_fallback,
    })
}

/// The `elif` branches of a conditional, which are its direct children.
pub fn else_if_branches(node: Node) -> Vec<Node> {
    children(node)
        .into_iter()
        .filter(|child| child.kind_name() == ELIF_EXPRESSION)
        .collect()
}
