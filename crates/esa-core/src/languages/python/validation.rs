//! # Python validation
//!
//! What the Python adapter knows about check-only validators: the statement kinds of a guard, and
//! how parameter and return annotations are spelled.

use super::literals::{IDENTIFIER, STRING};
use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::validation_syntax::{GuardSyntax, extract};
use crate::languages::{BooleanLiteralPolarity, FunctionHead, GuardedValidation, TypedParameter};
use crate::traversal::{Step, child_of_kind, children, named_children, walk};

/// The node kind of a type annotation.
const TYPE: &str = "type";
/// Return annotations that carry a boolean validator's narrowing to its callers.
const NARROWING_ANNOTATIONS: [&str; 2] = ["TypeGuard", "TypeIs"];

static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &["block"],
    conditional: "if_statement",
    rejections: &["raise_statement"],
    return_kind: Some("return_statement"),
    failure_calls: &[],
    empty_values: &["None"],
    is_non_executable: is_docstring,
    boolean_literal_value: |node, _| match node.kind_name() {
        "true" => Some(BooleanLiteralPolarity::True),
        "false" => Some(BooleanLiteralPolarity::False),
        _ => None,
    },
    preserves_checked_information: has_narrowing_return_annotation,
};

/// Whether a statement is a bare string literal: a docstring.
///
/// decision: a docstring is documentation, not executable work, so it is set aside like a comment
/// wherever it stands. Otherwise a validator would be reported or not depending on whether it has
/// a docstring.
fn is_docstring(node: Node) -> bool {
    node.kind_name() == "expression_statement"
        && matches!(named_children(node).as_slice(), [only] if only.kind_name() == STRING)
}

/// Whether a node subscripts one of the narrowing annotations: `TypeGuard[str]`, or the same
/// behind a module, as in `typing.TypeIs[str]`.
///
/// invariant: the grammar reads a subscript in an annotation as a `generic_type` (its first
/// identifier is the name) or, when the name is qualified, as a `subscript` of an `attribute`.
fn is_narrowing_subscript(node: Node, parsed: &ParsedSource) -> bool {
    let name = match node.kind_name() {
        "generic_type" => child_of_kind(node, IDENTIFIER),
        "subscript" => node.child_by_field_name("value").and_then(|value| {
            if value.kind_name() == "attribute" {
                value.child_by_field_name("attribute")
            } else {
                Some(value)
            }
        }),
        _ => None,
    };
    name.is_some_and(|name| NARROWING_ANNOTATIONS.contains(&parsed.text_of(name).as_str()))
}

/// decision: a `TypeGuard` or `TypeIs` return annotation carries the narrowing across the call, so
/// a boolean validator declared with one is not a plain boolean leak. The annotation is a `type`
/// node directly under the function definition, and the subscript may stand anywhere in it.
fn has_narrowing_return_annotation(
    function: Node,
    _condition: Option<Node>,
    parsed: &ParsedSource,
) -> bool {
    children(function)
        .into_iter()
        .filter(|child| child.kind_name() == TYPE)
        .any(|annotation| {
            walk(annotation).any(
                |step| matches!(step, Step::Enter(node) if is_narrowing_subscript(node, parsed)),
            )
        })
}

/// The name and annotation of a typed or typed-default parameter that has both an identifier and
/// a type among its children.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    if !matches!(
        node.kind_name(),
        "typed_parameter" | "typed_default_parameter"
    ) {
        return None;
    }
    let parts = children(node);
    let name = parts.iter().find(|part| part.kind_name() == IDENTIFIER)?;
    let annotation = parts.iter().find(|part| part.kind_name() == TYPE)?;
    Some(TypedParameter {
        name: parsed.text_of(*name),
        type_name: parsed.text_of(*annotation),
        is_receiver: false,
    })
}

/// The type a function definition declares after its `->`.
pub fn return_type(function: Node, parsed: &ParsedSource) -> Option<String> {
    function
        .child_by_field_name("return_type")
        .filter(|annotation| annotation.kind_name() == TYPE)
        .map(|annotation| parsed.text_of(annotation))
}

/// The rejecting guard a function consists of, when it is a check-only validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    extract(&GUARD_SYNTAX, head, parsed)
}

/// The generic type whose arguments are values, not types.
const LITERAL_TYPE: &str = "Literal";

/// Whether the subscript applies `Literal`, by that name or as an attribute such as
/// `typing.Literal`.
pub(super) fn is_literal_type(subscript: Node, parsed: &ParsedSource) -> bool {
    subscript.child_by_field_name("value").is_some_and(|value| {
        let name = match value.kind_name() {
            super::literals::ATTRIBUTE => value.child_by_field_name("attribute"),
            _ => Some(value),
        };
        name.is_some_and(|name| parsed.text_of(name) == LITERAL_TYPE)
    })
}
