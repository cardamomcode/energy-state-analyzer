//! # F# call arguments
//!
//! What the F# adapter knows about the arguments of a call. The grammar has no call node and no
//! argument list: `f a b` nests one application per argument, and `f (a, b)` applies a tuple.

use esa_grammars::{Node, ParsedSource};

use super::expressions::CONST;
use crate::traversal::children;

pub const APPLICATION: &str = "application_expression";
pub const TUPLE: &str = "tuple_expression";
pub const PAREN_EXPRESSION: &str = "paren_expression";

/// Whether a node is an argument of an application and not its callee, which is the first
/// child.
pub fn is_argument_of(application: Node, node: Node) -> bool {
    children(application).first() != Some(&node)
}

/// Whether a node is a `const` wrapping exactly a `bool`.
pub fn is_boolean_literal(node: Node, _parsed: &ParsedSource) -> bool {
    node.kind() == CONST && matches!(children(node).as_slice(), [only] if only.kind() == "bool")
}

/// Whether a tuple is the argument of an application, with or without parentheses around it:
/// `f (a, b)` puts a parenthesis node between the two.
fn is_tuple_argument(tuple: Node) -> bool {
    let mut current = tuple;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            PAREN_EXPRESSION => current = parent,
            APPLICATION => return is_argument_of(parent, current),
            _ => return false,
        }
    }
    false
}

/// Whether a node is passed by position: the argument of an application, or an element of a
/// tuple that is the argument of one.
///
/// invariant: a named argument's value sits one level deeper, inside an infix expression, and
/// never counts.
pub fn is_positional_call_argument(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        APPLICATION => is_argument_of(parent, node),
        TUPLE => is_tuple_argument(parent),
        _ => false,
    }
}

fn callee_of(application: Node) -> Option<Node> {
    children(application).first().copied()
}

/// Whether a node is the only argument of its call.
///
/// decision: a curried call nests one application per argument. A literal shares its call when
/// its application applies another application, or is itself applied to a further argument. A
/// tuple element is never alone.
pub fn is_sole_call_argument(node: Node) -> bool {
    let Some(application) = node.parent().filter(|parent| parent.kind() == APPLICATION) else {
        return false;
    };
    let applies_inner_call =
        callee_of(application).is_some_and(|callee| callee.kind() == APPLICATION);
    let is_applied_further = application
        .parent()
        .filter(|outer| outer.kind() == APPLICATION)
        .and_then(callee_of)
        .is_some_and(|callee| callee == application);
    !applies_inner_call && !is_applied_further
}

#[cfg(all(test, feature = "fsharp"))]
mod tests {
    use super::super::tests::{CALLS, lines};
    use crate::detectors::opaque_boolean::opaque_boolean;

    #[test]
    fn a_boolean_in_a_tuple_argument_is_opaque_with_or_without_parentheses() {
        assert_eq!(
            lines(opaque_boolean, "let g x =\n    setup (5, false)\n"),
            [1]
        );
        assert_eq!(
            lines(opaque_boolean, "let g x =\n    setup ((5, false))\n"),
            [1]
        );
        assert_eq!(
            lines(
                opaque_boolean,
                "let g x =\n    let pair = (5, false)\n    pair\n"
            ),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn a_boolean_is_opaque_only_among_other_curried_arguments() {
        assert_eq!(lines(opaque_boolean, CALLS), [5]);
    }
}
