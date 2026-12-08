//! # Erlang validation
//!
//! Recognizes a check-only validator: a function clause whose body is one `case` or `if` that
//! either fails with a terminating built-in function or hands back a verdict or the input.

use esa_grammars::{Node, ParsedSource};

use super::control_flow::{CASE_EXPR, CR_CLAUSE, IF_CLAUSE, IF_EXPR, TRUE};
use crate::languages::{FunctionHead, GuardedValidation, IdentityReturnPolicy, ValidationSuccess};
use crate::traversal::named_children;

const ATOM: &str = "atom";
const COMMENT: &str = "comment";
const FALSE: &str = "false";
/// The module qualifier of a built-in function called by its full name, colon included.
const ERLANG_MODULE: &str = "erlang:";
/// The pattern kinds that match one specific value.
const LITERAL_PATTERNS: [&str; 6] = ["atom", "integer", "float", "string", "list", "tuple"];

/// A node's named children without comments.
///
/// invariant: a comment never changes how many expressions a body or an argument list has.
fn expressions(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| child.kind() != COMMENT)
        .collect()
}

/// The only expression of a clause's body; `None` when the body has more or fewer.
fn single_expression(clause: Node) -> Option<Node> {
    match expressions(clause.child_by_field_name("body")?).as_slice() {
        [only] => Some(*only),
        _ => None,
    }
}

fn has_guard(clause: Node) -> bool {
    clause.child_by_field_name("guard").is_some()
}

/// Whether an expression calls a built-in function that ends the process or raises: `error` with
/// one or two arguments, `throw` or `exit` with one, called bare or as `erlang:…`.
///
/// decision: only these count as a rejection. An arbitrary call may return.
fn is_failure_call(node: Node, parsed: &ParsedSource) -> bool {
    let call = match node.kind() {
        "call" => Some(node),
        "remote"
            if node
                .child_by_field_name("module")
                .is_some_and(|module| parsed.text_of(module) == ERLANG_MODULE) =>
        {
            node.child_by_field_name("fun")
        }
        _ => None,
    };
    call.is_some_and(|call| {
        let name = call
            .child_by_field_name("expr")
            .map(|name| parsed.text_of(name));
        let arity = call
            .child_by_field_name("args")
            .map(|arguments| expressions(arguments).len());
        matches!(
            (name.as_deref(), arity),
            (Some("error"), Some(1 | 2)) | (Some("throw" | "exit"), Some(1))
        )
    })
}

/// What a success expression hands back: a variable is the input, `true` or `false` a verdict.
/// Anything else is not a validator's result.
fn validation_success<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<ValidationSuccess<'tree>> {
    match node.kind() {
        "var" => Some(ValidationSuccess::UnchangedInput(node)),
        ATOM if matches!(parsed.text_of(node).as_str(), TRUE | FALSE) => {
            Some(ValidationSuccess::BareBoolean(node))
        }
        _ => None,
    }
}

fn clauses_of<'tree>(decision: Node<'tree>, kind: &str) -> Vec<Node<'tree>> {
    named_children(decision)
        .into_iter()
        .filter(|child| child.kind() == kind)
        .collect()
}

/// The success of a rejecting clause followed by a success clause, each with one expression.
fn outcome<'tree>(
    rejection: Node<'tree>,
    success: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<ValidationSuccess<'tree>> {
    let failure = single_expression(rejection)?;
    let value = single_expression(success)?;
    if !is_failure_call(failure, parsed) {
        return None;
    }
    validation_success(value, parsed)
}

/// A `case` of two unguarded clauses: the first matches a literal and fails, the second succeeds.
fn case_validation<'tree>(
    decision: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<(Node<'tree>, ValidationSuccess<'tree>)> {
    let condition = decision.child_by_field_name("expr")?;
    let [rejection, success] = clauses_of(decision, CR_CLAUSE).try_into().ok()?;
    let rejects_a_literal = rejection
        .child_by_field_name("pat")
        .is_some_and(|pattern| LITERAL_PATTERNS.contains(&pattern.kind()));
    if !rejects_a_literal || has_guard(rejection) || has_guard(success) {
        return None;
    }
    Some((condition, outcome(rejection, success, parsed)?))
}

/// An `if` of two clauses: the first has a real guard and fails, the second is `true` and
/// succeeds.
fn if_validation<'tree>(
    decision: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<(Node<'tree>, ValidationSuccess<'tree>)> {
    let [rejection, success] = clauses_of(decision, IF_CLAUSE).try_into().ok()?;
    let condition = rejection.child_by_field_name("guard")?;
    let fallback = success.child_by_field_name("guard")?;
    let result = outcome(rejection, success, parsed)?;
    (parsed.text_of(condition) != TRUE && parsed.text_of(fallback) == TRUE)
        .then_some((condition, result))
}

/// The rejecting decision a function clause consists of, when it is a check-only validator.
///
/// decision: the body must be one decision expression and the rejection a terminating built-in
/// function, so a boolean query, or a clause that does other work, is not taken for a validator.
/// decision: a clause with a guard of its own is left alone; the guard already selects its input.
/// decision: returning the checked variable counts even though parameters are untyped, because
/// the failing built-in is strong evidence of a validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    let body = head.body.child_by_field_name("body")?;
    if has_guard(head.parameters_root) {
        return None;
    }
    let [decision] = expressions(body).try_into().ok()?;
    let (condition, success) = match decision.kind() {
        CASE_EXPR => case_validation(decision, parsed),
        IF_EXPR => if_validation(decision, parsed),
        _ => None,
    }?;
    Some(GuardedValidation {
        anchor: decision,
        condition,
        success,
        identity_return_policy: IdentityReturnPolicy::AcceptUntypedParameter,
    })
}

#[cfg(all(test, feature = "erlang"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Erlang, source).unwrap()
    }

    /// The first named node of the kind `kind`, in source order.
    fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && node.kind() == kind
                && node.is_named()
            {
                return node;
            }
        }
        panic!("no {kind} in the source");
    }

    /// The condition's text and whether the success is a bare boolean, for the first function.
    fn validator(source: &str) -> Option<(String, bool)> {
        let parsed = parse(source);
        let clause = first(&parsed, "function_clause");
        let head = FunctionHead {
            parameters_root: clause,
            parameters: None,
            body: clause,
        };
        guarded_validation(&head, &parsed).map(|found| {
            (
                parsed.text_of(found.condition),
                matches!(found.success, ValidationSuccess::BareBoolean(_)),
            )
        })
    }

    #[test]
    fn a_case_that_fails_on_a_literal_and_hands_back_the_input_is_a_validator() {
        assert_eq!(
            validator("check(X) -> case is_ok(X) of false -> error(badarg); _ -> X end."),
            Some(("is_ok(X)".to_owned(), false))
        );
    }

    #[test]
    fn an_if_that_fails_on_a_guard_and_answers_true_is_a_validator() {
        assert_eq!(
            validator("check(X) -> if X < 0 -> erlang:throw(negative); true -> true end."),
            Some(("X < 0".to_owned(), true))
        );
    }

    #[test]
    fn other_calls_other_arities_guards_and_extra_work_are_not_validators() {
        for source in [
            "check(X) -> case is_ok(X) of false -> log(bad); _ -> X end.",
            "check(X) -> case is_ok(X) of false -> exit(a, b); _ -> X end.",
            "check(X) when X > 0 -> case is_ok(X) of false -> error(badarg); _ -> X end.",
            "check(X) -> log(X), case is_ok(X) of false -> error(badarg); _ -> X end.",
            "check(X) -> case is_ok(X) of false -> error(badarg); _ -> {ok, X} end.",
            "check(X) -> if X < 0 -> error(negative); X > 9 -> true end.",
        ] {
            assert_eq!(validator(source), None, "{source}");
        }
    }

    #[test]
    fn a_comment_does_not_change_the_number_of_expressions() {
        assert_eq!(
            validator(
                "check(X) ->\n    % reject\n    case is_ok(X) of false -> error(badarg); _ -> X end."
            ),
            Some(("is_ok(X)".to_owned(), false))
        );
    }
}
