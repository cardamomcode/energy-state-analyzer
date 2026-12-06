//! # Validation syntax
//!
//! The grammar-neutral recognition of a check-only validator: a function whose body is one
//! rejecting guard, optionally followed by a return. Adapters supply the node kinds; this module
//! decides whether the shape is there and what the function returns on success.

use esa_grammars::{Node, ParsedSource};

use super::{
    BooleanLiteralPolarity, FunctionHead, GuardedValidation, IdentityReturnPolicy,
    ValidationSuccess,
};
use crate::traversal::named_children;

const COMMENT_KINDS: [&str; 3] = ["comment", "line_comment", "block_comment"];
/// The kind of a function application in a grammar where failing is a call such as `failwith`.
const APPLICATION: &str = "application_expression";

/// The grammar shapes that make up a guard in one language.
pub struct GuardSyntax {
    /// Kinds that only group statements and are looked through; never loops, handlers, or nested
    /// declarations.
    pub containers: &'static [&'static str],
    pub conditional: &'static str,
    /// Statement kinds that reject, such as a raise or throw.
    pub rejections: &'static [&'static str],
    /// The return statement kind; `None` in a grammar whose functions end in an expression.
    pub return_kind: Option<&'static str>,
    /// Names of functions whose application rejects.
    pub failure_calls: &'static [&'static str],
    /// Spellings of "no value", such as `None`.
    pub empty_values: &'static [&'static str],
    /// Whether a statement is documentation and not executable work.
    pub is_non_executable: fn(Node) -> bool,
    /// The polarity of a boolean literal, when this node is one.
    pub boolean_literal_value: fn(Node, &ParsedSource) -> Option<BooleanLiteralPolarity>,
    /// Whether the function's signature already carries the checked property to its callers. The
    /// condition is absent for the check before a guard is extracted and present after it, for a
    /// language whose contracts apply to one particular parameter.
    pub preserves_checked_information: fn(Node, Option<Node>, &ParsedSource) -> bool,
}

/// The named children of a node without comments and non-executable statements.
fn executable_children<'tree>(syntax: &GuardSyntax, node: Node<'tree>) -> Vec<Node<'tree>> {
    named_children(node)
        .into_iter()
        .filter(|child| {
            !COMMENT_KINDS.contains(&child.kind()) && !(syntax.is_non_executable)(*child)
        })
        .collect()
}

/// The statements a node stands for: itself, or the statements of its children when it is a
/// container, to any depth of nested containers.
fn statements<'tree>(syntax: &GuardSyntax, node: Node<'tree>) -> Vec<Node<'tree>> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(next) = pending.pop() {
        if syntax.containers.contains(&next.kind()) {
            pending.extend(executable_children(syntax, next).into_iter().rev());
        } else {
            found.push(next);
        }
    }
    found
}

/// The text of the leftmost callee of an application, however many arguments are applied.
fn callee(syntax: &GuardSyntax, application: Node, parsed: &ParsedSource) -> Option<String> {
    let mut current = application;
    while current.kind() == APPLICATION {
        current = *executable_children(syntax, current).first()?;
    }
    Some(parsed.text_of(current))
}

/// Whether a return statement returns exactly a `false` literal.
fn is_falsy_return(syntax: &GuardSyntax, statement: Node, parsed: &ParsedSource) -> bool {
    syntax.return_kind == Some(statement.kind())
        && match executable_children(syntax, statement).as_slice() {
            [value] => {
                (syntax.boolean_literal_value)(*value, parsed)
                    == Some(BooleanLiteralPolarity::False)
            }
            _ => false,
        }
}

/// Whether a branch does nothing but reject: one statement that raises, calls a failure function,
/// or returns `false`.
///
/// invariant: the whole branch must reject; a rejection nested in further control flow does not
/// count.
/// decision: a `false` return is a rejection and a `true` return is not, so a flipped validator
/// (`if ok: return True`) is never extracted.
fn rejects(syntax: &GuardSyntax, branch: Node, parsed: &ParsedSource) -> bool {
    match statements(syntax, branch).as_slice() {
        [statement] => {
            syntax.rejections.contains(&statement.kind())
                || (statement.kind() == APPLICATION
                    && callee(syntax, *statement, parsed)
                        .is_some_and(|name| syntax.failure_calls.contains(&name.as_str())))
                || is_falsy_return(syntax, *statement, parsed)
        }
        _ => false,
    }
}

/// A success value: a boolean literal is a bare verdict, anything else is taken as the input
/// handed back.
fn classify<'tree>(
    syntax: &GuardSyntax,
    value: Node<'tree>,
    parsed: &ParsedSource,
) -> ValidationSuccess<'tree> {
    match (syntax.boolean_literal_value)(value, parsed) {
        Some(_) => ValidationSuccess::BareBoolean(value),
        None => ValidationSuccess::UnchangedInput(value),
    }
}

fn value_or_empty<'tree>(
    syntax: &GuardSyntax,
    value: Node<'tree>,
    parsed: &ParsedSource,
) -> ValidationSuccess<'tree> {
    if syntax
        .empty_values
        .contains(&parsed.text_of(value).as_str())
    {
        ValidationSuccess::NoValue
    } else {
        classify(syntax, value, parsed)
    }
}

/// What the statement after the guard makes the function return, or `None` when it is not a plain
/// return of at most one value.
fn success<'tree>(
    syntax: &GuardSyntax,
    returned: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<ValidationSuccess<'tree>> {
    match syntax.return_kind {
        None => Some(value_or_empty(syntax, returned, parsed)),
        Some(kind) if returned.kind() != kind => None,
        Some(_) => match executable_children(syntax, returned).as_slice() {
            [] => Some(ValidationSuccess::NoValue),
            [value] => Some(value_or_empty(syntax, *value, parsed)),
            _ => None,
        },
    }
}

/// The statements of a function's body, whether the body is a block, a single conditional, or a
/// definition node that holds them among its children.
fn body_statements<'tree>(syntax: &GuardSyntax, head: &FunctionHead<'tree>) -> Vec<Node<'tree>> {
    let groups_statements =
        |node: &Node| syntax.containers.contains(&node.kind()) || node.kind() == syntax.conditional;
    if groups_statements(&head.body) {
        return statements(syntax, head.body);
    }
    executable_children(syntax, head.body)
        .into_iter()
        .filter(groups_statements)
        .flat_map(|node| statements(syntax, node))
        .collect()
}

/// The guard and success result of a function body that is exactly a guard, or a guard and a
/// return.
fn guard_and_success<'tree>(
    syntax: &GuardSyntax,
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<(Node<'tree>, ValidationSuccess<'tree>)> {
    match body_statements(syntax, head).as_slice() {
        [guard] => Some((*guard, ValidationSuccess::NoValue)),
        [guard, returned] => success(syntax, *returned, parsed).map(|result| (*guard, result)),
        _ => None,
    }
}

/// The rejecting guard a function consists of, with what the function returns when the guard
/// passes.
///
/// decision: only a guard and an optional return are accepted, so mutation, recovery, and
/// intervening work cannot pass for a check-only validator.
/// invariant: `None` when the signature already preserves the checked information.
pub fn extract<'tree>(
    syntax: &GuardSyntax,
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    if (syntax.preserves_checked_information)(head.parameters_root, None, parsed) {
        return None;
    }
    let (guard, result) = guard_and_success(syntax, head, parsed)?;
    if guard.kind() != syntax.conditional {
        return None;
    }
    let (condition, success) = match executable_children(syntax, guard).as_slice() {
        [condition, rejection] if rejects(syntax, *rejection, parsed) => (*condition, result),
        // An expression grammar's `if condition then false else <success>`: the then branch is a
        // bare `false` and the else branch is itself the success value. A statement grammar's
        // branches are blocks or clauses, never bare literals, so it cannot match here.
        [condition, then_branch, else_branch]
            if (syntax.boolean_literal_value)(*then_branch, parsed)
                == Some(BooleanLiteralPolarity::False) =>
        {
            (*condition, classify(syntax, *else_branch, parsed))
        }
        _ => return None,
    };
    let preserved =
        (syntax.preserves_checked_information)(head.parameters_root, Some(condition), parsed);
    (!preserved).then_some(GuardedValidation {
        anchor: guard,
        condition,
        success,
        identity_return_policy: IdentityReturnPolicy::RequireParameterAnnotation,
    })
}
