//! # F# expressions
//!
//! What the F# adapter knows about comparisons and string dispatch. The grammar has no node
//! of its own for a boolean operator, a comparison, or a named argument: all are infix
//! expressions, told apart by operator text and position.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::arguments::{APPLICATION, PAREN_EXPRESSION, TUPLE, is_argument_of};
use crate::languages::EqualityComparison;
use crate::languages::comparison_syntax::ComparisonOperators;
use crate::traversal::{child_of_kind, children, named_child_of_kind, named_children};

pub const MATCH_EXPRESSION: &str = "match_expression";
pub const STRING: &str = "string";
/// The node a literal is wrapped in.
pub const CONST: &str = "const";
pub const VARIABLE_REFERENCE: &str = "long_identifier_or_op";
pub const INFIX_EXPRESSION: &str = "infix_expression";
const INFIX_OPERATOR: &str = "infix_op";

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["="],
    not_equal: &["<>"],
};

pub fn operator_of(node: Node) -> Option<Node> {
    child_of_kind(node, INFIX_OPERATOR)
}

/// Whether a node is an argument of a call, directly or through parentheses and tuples.
///
/// decision: a named argument, `set (name = "alpha")`, parses exactly as the comparison
/// `name = "alpha"`. In argument position it is taken for a named argument, so that it is not
/// counted as a comparison with a string literal. A record field, `{ Name = "one" }`, has its
/// own node kind and never gets here.
fn is_named_argument_position(node: Node) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        match parent.kind_name() {
            PAREN_EXPRESSION | TUPLE => current = parent,
            APPLICATION => return is_argument_of(parent, current),
            _ => return false,
        }
    }
    false
}

/// A literal without the `const` node around it, so its kind is the literal's own.
fn unwrapped(node: Node) -> Node {
    match children(node).as_slice() {
        [literal] if node.kind_name() == CONST => *literal,
        _ => node,
    }
}

/// The comparison an infix expression makes with `=` or `<>`, unless it is a named argument.
///
/// invariant: a literal operand on either side is unwrapped from its `const` node, so
/// `"a" = x` and `x = "a"` compare the same two things.
pub fn equality_comparisons<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<EqualityComparison<'tree>> {
    if node.kind_name() != INFIX_EXPRESSION {
        return Vec::new();
    }
    let Some(operator) = operator_of(node) else {
        return Vec::new();
    };
    let Some(polarity) = EQUALITY_OPERATORS.polarity(&parsed.text_of(operator)) else {
        return Vec::new();
    };
    // Asked last: it climbs from the node, which costs the parser a descent from the root.
    if is_named_argument_position(node) {
        return Vec::new();
    }
    let operands: Vec<Node> = children(node)
        .into_iter()
        .filter(|child| *child != operator)
        .collect();
    match operands.as_slice() {
        [left, right] => vec![EqualityComparison {
            left: unwrapped(*left),
            right: unwrapped(*right),
            polarity,
        }],
        _ => Vec::new(),
    }
}

/// The string literal a match rule's pattern is or directly holds. The pattern is the rule's
/// first named child.
fn string_case(rule: Node) -> Option<Node> {
    let pattern = *named_children(rule).first()?;
    if pattern.kind_name() == STRING {
        return Some(pattern);
    }
    named_child_of_kind(pattern, STRING)
}

/// The variable a `match` dispatches on and its string-literal cases, when it has both.
///
/// decision: a `match` on string literals is the idiomatic stringly-typed dispatch in this
/// language. Only a plain variable is taken as the scrutinee, so the dispatch has one name.
pub fn match_string_cases(node: Node) -> Option<(Node, Vec<Node>)> {
    if node.kind_name() != MATCH_EXPRESSION {
        return None;
    }
    let parts = named_children(node);
    let scrutinee = *parts
        .iter()
        .find(|part| part.kind_name() == VARIABLE_REFERENCE)?;
    let cases: Vec<Node> = parts
        .iter()
        .filter(|part| part.kind_name() == "rules")
        .flat_map(|rules| named_children(*rules))
        .filter_map(string_case)
        .collect();
    (!cases.is_empty()).then_some((scrutinee, cases))
}
