//! # Python
//!
//! Adapter for the `tree-sitter-python` grammar.

use esa_grammars::{Node, ParsedSource};

use super::cognitive_syntax::classify;
use super::{BooleanOperator, CallableView, CognitiveStructure, LanguageAdapter};
use crate::traversal::{children, named_children};

const FUNCTION_DEFINITION: &str = "function_definition";
const LAMBDA: &str = "lambda";
const MATCH_STATEMENT: &str = "match_statement";
/// How a `case` arm that matches anything is spelled; with one, a `match` has no unmatched path.
const FALLBACK_CASE: &str = "case _";
const PARAMETER_KINDS: [&str; 4] = [
    "identifier",
    "default_parameter",
    "typed_parameter",
    "typed_default_parameter",
];

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    nesting_control_kinds: &[
        "if_statement",
        "for_statement",
        "while_statement",
        "with_statement",
        "try_statement",
        MATCH_STATEMENT,
    ],
    decision_kinds: &[
        "if_statement",
        "elif_clause",
        "while_statement",
        "for_statement",
        "except_clause",
        "conditional_expression",
        MATCH_STATEMENT,
    ],
    callable_views,
    is_function_definition: |node| node.kind() == FUNCTION_DEFINITION,
    boolean_operator,
    is_try_else_clause,
    cyclomatic_branch_count,
    cognitive_structure,
};

/// The explicit parameters in the first direct child of `node` with the kind `container`.
///
/// decision: a parameter is an identifier or a default, typed, or typed-default parameter. `self`
/// and `cls` are identifiers and count; `*args`, `**kwargs`, and the `/` and `*` separators do not.
fn parameters_of<'tree>(container: &str, node: Node<'tree>) -> Vec<Node<'tree>> {
    let explicit = |parameters: Node<'tree>| {
        children(parameters)
            .into_iter()
            .filter(|child| PARAMETER_KINDS.contains(&child.kind()))
            .collect()
    };
    children(node)
        .into_iter()
        .find(|child| child.kind() == container)
        .map(explicit)
        .unwrap_or_default()
}

/// Named functions and lambdas, each measured over its `body` field.
fn callable_views(node: Node<'_>) -> Vec<CallableView<'_>> {
    let container = match node.kind() {
        FUNCTION_DEFINITION => "parameters",
        LAMBDA => "lambda_parameters",
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node.child_by_field_name("body").unwrap_or(node),
        parameters: parameters_of(container, node),
    }]
}

fn boolean_operator(node: Node) -> Option<BooleanOperator> {
    if node.kind() != "boolean_operator" {
        return None;
    }
    children(node)
        .into_iter()
        .find_map(|child| match child.kind() {
            "and" => Some(BooleanOperator::And),
            "or" => Some(BooleanOperator::Or),
            _ => None,
        })
}

/// decision: `else_clause` is shared by `if`, `for`, `while`, and `try`, but only a `try`'s else
/// is a decision point, as in ruff's C901.
fn is_try_else_clause(node: Node) -> bool {
    node.kind() == "else_clause"
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == "try_statement")
}

/// A `match` has one outcome per `case`, plus the unmatched path unless a `case _` catches it.
fn cyclomatic_branch_count(node: Node, parsed: &ParsedSource) -> Option<usize> {
    if node.kind() != MATCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind() == "case_clause")
        .collect();
    let has_fallback = cases
        .iter()
        .any(|case| parsed.text_of(*case).contains(FALLBACK_CASE));
    Some(cases.len() + usize::from(!has_fallback))
}

fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 6] = [
        "if_statement",
        "elif_clause",
        "for_statement",
        "while_statement",
        "except_clause",
        MATCH_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}
