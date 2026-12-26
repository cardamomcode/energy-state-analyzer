//! # Cognitive syntax
//!
//! The grammar-neutral part of cognitive classification: which nodes are `else if` continuations,
//! which children are a control structure's bodies, and which jumps break linear flow. Adapters
//! supply only their decision node kinds.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{BooleanOperator, CognitiveIncrement, CognitiveStructure};
use crate::traversal::{children, is_comment, named_children};

const CONDITIONAL_KINDS: [&str; 2] = ["if_statement", "if_expression"];
const ELIF_KINDS: [&str; 2] = ["elif_clause", "elif_expression"];
/// What every grammar calls an anonymous function written inside another callable.
///
/// invariant: whatever is inside one is a level deeper for the callable around it, in every
/// language: a reader of the callback still holds the function around it.
const CLOSURE_KINDS: [&str; 8] = [
    "closure_expression",
    "arrow_function",
    "lambda",
    "lambda_expression",
    "lambda_literal",
    "fun_expression",
    "function_expression",
    "anonymous_method_expression",
];
/// Field names under which grammars store a control structure's bodies.
const BODY_FIELDS: [&str; 6] = [
    "body",
    "consequence",
    "then",
    "else",
    "alternative",
    "block",
];
const TERNARY_KINDS: [&str; 2] = ["ternary_expression", "conditional_expression"];
const ELSE_CLAUSE: &str = "else_clause";
const ELSE_KEYWORD: &str = "else";

/// How a grammar writes its short-circuit `and` and `or`: the expression that holds the
/// operator, and the kinds of the operator tokens. A token's kind is its spelling.
///
/// decision: one description per grammar and one reading of it. Seven adapters differed only
/// in these names.
pub struct BooleanSyntax {
    pub expression: &'static str,
    pub and: &'static [&'static str],
    pub or: &'static [&'static str],
}

impl BooleanSyntax {
    /// The boolean operator a node applies, when it is this grammar's boolean expression.
    ///
    /// invariant: the operator is a direct child of the expression and is found by its kind,
    /// so an operand that merely contains the spelling is not an operator.
    pub fn operator_of(&self, node: Node) -> Option<BooleanOperator> {
        if node.kind_name() != self.expression {
            return None;
        }
        children(node).into_iter().find_map(|child| {
            if self.and.contains(&child.kind_name()) {
                Some(BooleanOperator::And)
            } else if self.or.contains(&child.kind_name()) {
                Some(BooleanOperator::Or)
            } else {
                None
            }
        })
    }
}

fn is_conditional(node: Node) -> bool {
    CONDITIONAL_KINDS.contains(&node.kind_name())
}

fn is_elif(node: Node) -> bool {
    ELIF_KINDS.contains(&node.kind_name())
}

/// The branch that follows an `else` keyword directly inside `node`, comments aside, in grammars
/// without an else-clause wrapper.
fn after_else(node: Node<'_>) -> Option<Node<'_>> {
    children(node)
        .into_iter()
        .filter(|child| !is_comment(*child))
        .skip_while(|child| child.kind_name() != ELSE_KEYWORD)
        .nth(1)
}

/// Whether a conditional is the `if` of an `else if`.
///
/// invariant: decided by position alone — an `if` inside braces after `else` is genuine nesting,
/// not an else-if, however little else the braces hold.
fn is_else_if(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind_name() == ELSE_CLAUSE
            || (is_conditional(parent) && after_else(parent) == Some(node))
    })
}

/// The children of a control structure that are its bodies, whether spelled as blocks or as single
/// statements, without the branches that continue the structure at the same level.
fn nested_children(node: Node<'_>) -> Vec<Node<'_>> {
    let named = named_children(node);
    let fields: Vec<Node> = BODY_FIELDS
        .iter()
        .filter_map(|field| node.child_by_field_name(field))
        .collect();

    let bodies = if !fields.is_empty() {
        fields
    } else if is_conditional(node) || is_elif(node) {
        let condition = node
            .child_by_field_name("condition")
            .or_else(|| node.child_by_field_name("guard"));
        named
            .into_iter()
            .filter(|child| condition != Some(*child))
            .collect()
    } else {
        match node.kind_name() {
            "when_expression" => named
                .into_iter()
                .filter(|child| child.kind_name() == "when_entry")
                .collect(),
            "do_while_statement" => named.into_iter().take(1).collect(),
            _ => named.into_iter().next_back().into_iter().collect(),
        }
    };

    let continues = |child: Node| {
        child.kind_name() == ELSE_CLAUSE
            || is_elif(child)
            || (is_conditional(child) && is_else_if(child))
    };
    bodies
        .into_iter()
        .filter(|child| !continues(*child))
        .collect()
}

/// Whether a `rule` is an F# exception handler and not an ordinary match arm.
fn is_catch_rule(node: Node) -> bool {
    node.kind_name() == "rule"
        && node
            .parent()
            .and_then(|parent| parent.parent())
            .is_some_and(|owner| owner.kind_name() == "try_expression")
}

/// Whether a node is a `goto` or a labelled `break`/`continue`. Unlabelled jumps add nothing.
fn is_label_jump(node: Node, parsed: &ParsedSource) -> bool {
    match node.kind_name() {
        "goto_statement" => true,
        "break_statement" | "continue_statement" => node.named_child_count() > 0,
        // decision: the Kotlin grammar parses `break@target` as a label plus an identifier, while
        // `return@target` stays a return expression and adds nothing.
        "labeled_expression" => node
            .named_child(0)
            .is_some_and(|label| matches!(parsed.text_of(label).as_str(), "break@" | "continue@")),
        _ => false,
    }
}

/// The two branches of a ternary: its `consequence` and `alternative` fields, or its first and
/// last named children in a grammar without those fields.
fn ternary_branches(node: Node<'_>) -> Vec<Node<'_>> {
    let fields: Vec<Node> = ["consequence", "alternative"]
        .iter()
        .filter_map(|field| node.child_by_field_name(field))
        .collect();
    if !fields.is_empty() {
        return fields;
    }
    let named = named_children(node);
    [named.first(), named.last()]
        .into_iter()
        .flatten()
        .copied()
        .collect()
}

/// Parentheses are a boolean group only around exactly one expression.
fn group<'tree>(node: Node<'tree>) -> Option<CognitiveStructure<'tree>> {
    match named_children(node).as_slice() {
        [inner] => Some(CognitiveStructure::BooleanGroup(*inner)),
        _ => None,
    }
}

/// An `else` clause continues its structure, except a `try`'s else (no break in flow) and an
/// `else if` (scored at the `if`).
fn else_clause<'tree>(node: Node<'tree>) -> Option<CognitiveStructure<'tree>> {
    let try_else = node
        .parent()
        .is_some_and(|parent| parent.kind_name() == "try_statement");
    let else_if = after_else(node).is_some_and(is_conditional);
    (!try_else && !else_if)
        .then(|| CognitiveStructure::Flow(CognitiveIncrement::Hybrid, named_children(node)))
}

/// A bare `else` keyword scores in a grammar without an else-clause wrapper, when it belongs to a
/// conditional and is not followed by another conditional.
fn else_keyword<'tree>(node: Node<'tree>) -> Option<CognitiveStructure<'tree>> {
    let plain_else =
        |parent: &Node| is_conditional(*parent) && !after_else(*parent).is_some_and(is_conditional);
    node.parent()
        .filter(plain_else)
        .map(|_| CognitiveStructure::Flow(CognitiveIncrement::Fundamental, Vec::new()))
}

/// The role of a node whose kind has no fixed meaning: a continuation, a structural decision, a
/// ternary, or a labelled jump, tried in that order.
fn flow<'tree>(
    decisions: &[&str],
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    use CognitiveIncrement::{Fundamental, Hybrid, Structural};
    use CognitiveStructure::Flow;

    let kind = node.kind_name();
    if is_elif(node) || (is_conditional(node) && is_else_if(node)) {
        Some(Flow(Hybrid, nested_children(node)))
    } else if decisions.contains(&kind) || is_catch_rule(node) {
        Some(Flow(Structural, nested_children(node)))
    } else if TERNARY_KINDS.contains(&kind) {
        Some(Flow(Structural, ternary_branches(node)))
    } else {
        is_label_jump(node, parsed).then(|| Flow(Fundamental, Vec::new()))
    }
}

/// The cognitive role of `node`, given the adapter's structural decision kinds.
///
/// decision: else-if wrappers and body fields are normalized here, so the detector holds no
/// grammar names and optional braces cannot change a score.
/// invariant: parentheses, closures, and `else` are decided by kind alone, before the adapter's
/// decision kinds are consulted; such a node has no other role even when its own case yields none.
pub fn classify<'tree>(
    decisions: &[&str],
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    match node.kind_name() {
        "parenthesized_expression" | "paren_expression" => group(node),
        kind if CLOSURE_KINDS.contains(&kind) => Some(CognitiveStructure::Closure),
        ELSE_CLAUSE => else_clause(node),
        ELSE_KEYWORD => else_keyword(node),
        _ => flow(decisions, node, parsed),
    }
}
