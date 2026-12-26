//! # Rust validation
//!
//! Recognizes a check-only validator: a function that returns `Result` or `Option`, rejects
//! with `Err(…)` or `None`, and otherwise hands its input back unchanged in `Ok` or `Some`.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::{FunctionHead, GuardedValidation, IdentityReturnPolicy, ValidationSuccess};
use crate::traversal::{is_comment, named_children};

const IDENTIFIER: &str = "identifier";
const EXPRESSION_STATEMENT: &str = "expression_statement";
const RETURN_EXPRESSION: &str = "return_expression";
/// The rejection of an `Option`, which carries no payload.
const NONE: &str = "None";
/// The pattern that matches anything.
const WILDCARD: &str = "_";
/// The pattern kinds that select specific values, so that an arm with one rejects selectively.
const SELECTIVE_PATTERNS: [&str; 6] = [
    "integer_literal",
    "char_literal",
    "string_literal",
    "boolean_literal",
    "slice_pattern",
    "tuple_pattern",
];

/// How a return type spells its rejection and its success.
#[derive(Clone, Copy)]
struct Carrier {
    rejection: &'static str,
    success: &'static str,
}

/// A node's named children without comments.
fn expressions(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| !is_comment(*child))
        .collect()
}

/// The expression inside expression statements and `return`s, as long as each holds exactly one.
/// Other control flow is not looked through.
fn unwrap(node: Node) -> Node {
    let mut current = node;
    while matches!(
        current.kind_name(),
        EXPRESSION_STATEMENT | RETURN_EXPRESSION
    ) {
        match expressions(current).as_slice() {
            [value] => current = *value,
            _ => break,
        }
    }
    current
}

/// The carrier a function returns: `Result<…>` or `Option<…>`, written unqualified.
fn carrier(head: &FunctionHead, parsed: &ParsedSource) -> Option<Carrier> {
    let return_type = head.parameters_root.child_by_field_name("return_type")?;
    if return_type.kind_name() != "generic_type" {
        return None;
    }
    let name = *expressions(return_type).first()?;
    if name.kind_name() != "type_identifier" {
        return None;
    }
    match parsed.text_of(name).as_str() {
        "Result" => Some(Carrier {
            rejection: "Err",
            success: "Ok",
        }),
        "Option" => Some(Carrier {
            rejection: NONE,
            success: "Some",
        }),
        _ => None,
    }
}

/// The single argument of a direct call of the constructor `variant`.
fn variant_payload<'tree>(
    variant: &str,
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<Node<'tree>> {
    let value = unwrap(node);
    if value.kind_name() != "call_expression" {
        return None;
    }
    let name = value.child_by_field_name("function")?;
    let arguments = value.child_by_field_name("arguments")?;
    if name.kind_name() != IDENTIFIER || parsed.text_of(name) != variant {
        return None;
    }
    match expressions(arguments).as_slice() {
        [payload] => Some(*payload),
        _ => None,
    }
}

/// Whether an expression is a complete, direct rejection: `None`, or the rejecting constructor
/// with one payload. A fallible call or a nested return is not.
fn rejects(variant: &str, node: Node, parsed: &ParsedSource) -> bool {
    let value = unwrap(node);
    if variant == NONE {
        value.kind_name() == IDENTIFIER && parsed.text_of(value) == NONE
    } else {
        variant_payload(variant, value, parsed).is_some()
    }
}

/// The success of an expression that wraps a plain identifier in the success constructor.
fn success<'tree>(
    variant: &str,
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<ValidationSuccess<'tree>> {
    variant_payload(variant, node, parsed)
        .filter(|value| value.kind_name() == IDENTIFIER)
        .map(ValidationSuccess::UnchangedInput)
}

/// Whether a block is exactly one `return` of a rejection, written as a statement.
fn early_rejects(variant: &str, body: Node, parsed: &ParsedSource) -> bool {
    let [statement] = expressions(body)[..] else {
        return false;
    };
    statement.kind_name() == EXPRESSION_STATEMENT
        && matches!(
            expressions(statement).as_slice(),
            [returned] if returned.kind_name() == RETURN_EXPRESSION
                && rejects(variant, *returned, parsed)
        )
}

/// The decision, its condition, and the success of a validator.
type Found<'tree> = (Node<'tree>, Node<'tree>, ValidationSuccess<'tree>);

/// An `if` without `else` that returns a rejection early, followed directly by the success.
fn guarded_if<'tree>(
    carrier: Carrier,
    items: &[Node<'tree>],
    parsed: &ParsedSource,
) -> Option<Found<'tree>> {
    let [guard, returned] = items else {
        return None;
    };
    let decision = unwrap(*guard);
    if decision.kind_name() != "if_expression"
        || decision.child_by_field_name("alternative").is_some()
    {
        return None;
    }
    let condition = decision.child_by_field_name("condition")?;
    let body = decision.child_by_field_name("consequence")?;
    if !early_rejects(carrier.rejection, body, parsed) {
        return None;
    }
    Some((
        decision,
        condition,
        success(carrier.success, *returned, parsed)?,
    ))
}

/// Whether an arm's pattern selects specific values and has no guard.
///
/// decision: the grammar puts an arm's guard inside its pattern node. A second named child makes
/// the rejection conditional, and then it cannot establish the checked fact.
fn is_selective(pattern: Node) -> bool {
    matches!(
        expressions(pattern).as_slice(),
        [value] if SELECTIVE_PATTERNS.contains(&value.kind_name())
    )
}

/// A `match` of two arms: the first selects values and rejects, the second is `_` and succeeds.
fn matched<'tree>(
    carrier: Carrier,
    items: &[Node<'tree>],
    parsed: &ParsedSource,
) -> Option<Found<'tree>> {
    let [statement] = items else {
        return None;
    };
    let decision = unwrap(*statement);
    if decision.kind_name() != "match_expression" {
        return None;
    }
    let condition = decision.child_by_field_name("value")?;
    let [invalid, valid] = decision
        .child_by_field_name("body")
        .map(expressions)
        .unwrap_or_default()[..]
    else {
        return None;
    };
    let pattern = invalid.child_by_field_name("pattern")?;
    let fallback = valid.child_by_field_name("pattern")?;
    let failure = invalid.child_by_field_name("value")?;
    let returned = valid.child_by_field_name("value")?;
    let fits = is_selective(pattern)
        && parsed.text_of(fallback) == WILDCARD
        && rejects(carrier.rejection, failure, parsed);
    if !fits {
        return None;
    }
    Some((
        decision,
        condition,
        success(carrier.success, returned, parsed)?,
    ))
}

/// The rejecting decision a function consists of, when it is a check-only validator.
///
/// decision: a `Result` or `Option` return alone says nothing about what was checked. The
/// function must reject locally and hand the original input back inside `Ok` or `Some`.
/// decision: returning the checked parameter counts whatever its type, because the carrier and
/// the rejection are strong evidence of a validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    let carrier = carrier(head, parsed)?;
    let items = expressions(head.body);
    let (anchor, condition, success) =
        guarded_if(carrier, &items, parsed).or_else(|| matched(carrier, &items, parsed))?;
    Some(GuardedValidation {
        anchor,
        condition,
        success,
        identity_return_policy: IdentityReturnPolicy::AcceptUntypedParameter,
    })
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;

    /// The condition's text of the validator the first function of a source is, if it is one.
    fn validator(source: &str) -> Option<String> {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        let function = named_children(parsed.tree().root_node())[0];
        let head = FunctionHead {
            parameters_root: function,
            parameters: function.child_by_field_name("parameters"),
            body: function.child_by_field_name("body").unwrap_or(function),
        };
        guarded_validation(&head, &parsed).map(|found| parsed.text_of(found.condition))
    }

    #[test]
    fn an_early_err_return_followed_by_ok_of_the_input_is_a_validator() {
        assert_eq!(
            validator(
                "fn check(s: &str) -> Result<&str, E> { if s.is_empty() { return Err(E::Empty); } Ok(s) }"
            ),
            Some("s.is_empty()".to_owned())
        );
    }

    #[test]
    fn an_option_rejects_with_none_and_a_comment_does_not_count_as_a_statement() {
        assert_eq!(
            validator(
                "fn check(n: u8) -> Option<u8> {\n    // reject zero\n    if n == 0 { return None; }\n    Some(n)\n}"
            ),
            Some("n == 0".to_owned())
        );
    }

    #[test]
    fn a_two_arm_match_that_rejects_a_literal_and_falls_back_is_a_validator() {
        assert_eq!(
            validator(
                "fn check(n: u8) -> Result<u8, E> { match n { 0 => Err(E::Zero), _ => Ok(n) } }"
            ),
            Some("n".to_owned())
        );
    }

    #[test]
    fn other_returns_changed_values_else_branches_and_guarded_arms_are_not_validators() {
        for source in [
            "fn check(n: u8) -> u8 { if n == 0 { return 1; } n }",
            "fn check(n: u8) -> Result<u8, E> { if n == 0 { return Err(E::Zero); } Ok(n + 1) }",
            "fn check(n: u8) -> Result<u8, E> { if n == 0 { return Err(E::Zero); } else { log(); } Ok(n) }",
            "fn check(n: u8) -> Result<u8, E> { if n == 0 { log(); return Err(E::Zero); } Ok(n) }",
            "fn check(n: u8) -> Result<u8, E> { match n { 0 if strict() => Err(E::Zero), _ => Ok(n) } }",
            "fn check(n: u8) -> std::result::Result<u8, E> { if n == 0 { return Err(E::Zero); } Ok(n) }",
        ] {
            assert_eq!(validator(source), None, "{source}");
        }
    }
}
