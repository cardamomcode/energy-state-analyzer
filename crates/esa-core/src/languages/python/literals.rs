//! # Python literals
//!
//! What the Python adapter knows about literals and the comparisons they take part in: which
//! numbers a type alias or a parameter default names, which strings are templates, and which
//! comparisons test equality or membership.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::structure::base_class_names;
use crate::languages::{ComparisonPolarity, EqualityComparison, MembershipComparison};
use crate::text::without_delimiters;
use crate::traversal::{children, named_children};

pub const STRING: &str = "string";
pub const CALL: &str = "call";
pub const ATTRIBUTE: &str = "attribute";
pub const IDENTIFIER: &str = "identifier";
/// A comparison's children alternate operand, operator, operand.
const OPERAND_OPERATOR_OPERAND: usize = 3;
/// The enum types of the standard library's `enum` module.
const ENUM_BASES: [&str; 6] = ["Enum", "IntEnum", "StrEnum", "Flag", "IntFlag", "ReprEnum"];

/// Whether a node is a `Literal[...]` type inside a `type` alias statement, so that the alias names
/// the literals listed as its members.
///
/// decision: `type Arity4 = Literal[4]` is a constant definition at any depth. An inline
/// `Literal[4]` annotation stays visible, which steers literal types toward a named alias.
/// decision: only the members of `Literal[...]` are named. Other numbers in an alias value, such
/// as the bounds in `type Age = Annotated[int, Field(ge=18)]`, are arguments nothing names.
/// decision: the type is recognized by the bare name `Literal`, without symbol resolution. A
/// qualified `typing.Literal[4]` parses as a subscript, whose key is exempt anyway.
fn is_aliased_literal_type(node: Node, parsed: &ParsedSource) -> bool {
    node.kind_name() == "generic_type"
        && node
            .named_child(0)
            .is_some_and(|name| name.kind_name() == IDENTIFIER && parsed.text_of(name) == "Literal")
        && std::iter::successors(node.parent(), Node::parent)
            .any(|above| above.kind_name() == "type_alias_statement")
}

/// Whether an enum class makes a member of an assignment to this target.
///
/// decision: `_sunder_`, `__dunder__` and private names are ordinary attributes, as `enum` treats
/// them.
fn is_member_name(target: Node, parsed: &ParsedSource) -> bool {
    match target.kind_name() {
        IDENTIFIER => {
            let name = parsed.text_of(target);
            let is_sunder_or_dunder = name.starts_with('_') && name.ends_with('_');
            !is_sunder_or_dunder && !name.starts_with("__")
        }
        "pattern_list" | "tuple_pattern" => named_children(target)
            .into_iter()
            .all(|element| is_member_name(element, parsed)),
        _ => false,
    }
}

/// Whether a node is a member of an enum class: an assignment directly in the body of a class that
/// names one of the standard enum types as a base.
///
/// decision: the member is the name of its value, so extracting a constant would only add a second
/// name. The casing of the member does not matter.
/// decision: the base is recognized by the last segment of its name, without symbol resolution, so
/// a class deriving from a project's own enum base is not recognized.
pub fn is_enum_member(node: Node, parsed: &ParsedSource) -> bool {
    let class = node
        .parent()
        .filter(|statement| statement.kind_name() == "expression_statement")
        .and_then(|statement| statement.parent())
        .and_then(|body| body.parent())
        .filter(|class| class.kind_name() == "class_definition");
    node.kind_name() == "assignment"
        && node
            .child_by_field_name("left")
            .is_some_and(|target| is_member_name(target, parsed))
        && class.is_some_and(|class| {
            base_class_names(class, parsed).iter().any(|base| {
                let name = base.rsplit('.').next().unwrap_or(base);
                ENUM_BASES.contains(&name)
            })
        })
}

/// Whether a node names the numbers inside it: a member of an aliased `Literal` type or of an enum.
pub fn is_explicit_constant(node: Node, parsed: &ParsedSource) -> bool {
    is_aliased_literal_type(node, parsed) || is_enum_member(node, parsed)
}

/// Whether a node is the value of a default or typed-default parameter.
pub fn is_default_parameter_value(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        matches!(
            parent.kind_name(),
            "default_parameter" | "typed_default_parameter"
        ) && parent
            .child_by_field_name("value")
            .is_some_and(|value| value.id() == node.id())
    })
}

/// Whether a string is an f-string with an interpolation, the left operand of `%` formatting, or
/// the receiver of a `.format(...)` call.
///
/// decision: recognized from syntax alone, without resolving what `format` refers to.
pub fn is_formatted_or_interpolated_string(node: Node, parsed: &ParsedSource) -> bool {
    if children(node)
        .iter()
        .any(|child| child.kind_name() == "interpolation")
    {
        return true;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    let siblings = children(parent);
    if siblings.first() != Some(&node) {
        return false;
    }
    match parent.kind_name() {
        "binary_operator" => siblings.iter().any(|child| child.kind_name() == "%"),
        ATTRIBUTE => {
            let method = siblings
                .iter()
                .find(|child| child.kind_name() == IDENTIFIER);
            method.is_some_and(|name| parsed.text_of(*name) == "format")
                && parent.parent().is_some_and(|call| call.kind_name() == CALL)
        }
        _ => false,
    }
}

/// The children of a comparison with their neighbours: `(left, operator, right)` for every child
/// that has one on each side.
fn operator_positions<'tree>(node: Node<'tree>) -> Vec<(Node<'tree>, Node<'tree>, Node<'tree>)> {
    if node.kind_name() != "comparison_operator" {
        return Vec::new();
    }
    children(node)
        .windows(OPERAND_OPERATOR_OPERAND)
        .map(|window| (window[0], window[1], window[2]))
        .collect()
}

/// The `==` and `!=` comparisons of a comparison node; a chain yields one per operator.
pub fn equality_comparisons<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<EqualityComparison<'tree>> {
    operator_positions(node)
        .into_iter()
        .filter_map(|(left, operator, right)| {
            let polarity = match parsed.text_of(operator).as_str() {
                "==" => ComparisonPolarity::Equal,
                "!=" => ComparisonPolarity::NotEqual,
                _ => return None,
            };
            Some(EqualityComparison {
                left,
                right,
                polarity,
            })
        })
        .collect()
}

/// The contents of a tuple, list, or set whose every element is a string; `None` when it is empty
/// or holds anything else.
fn string_values(collection: Node, parsed: &ParsedSource) -> Option<Vec<String>> {
    let elements = named_children(collection);
    let all_strings =
        !elements.is_empty() && elements.iter().all(|element| element.kind_name() == STRING);
    all_strings.then(|| {
        elements
            .into_iter()
            .map(|element| without_delimiters(&parsed.text_of(element)).unwrap_or_default())
            .collect()
    })
}

/// The `value in ("a", "b")` tests of a comparison node. `not in` is a different operator and is
/// not a membership test here.
pub fn membership_comparisons<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<MembershipComparison<'tree>> {
    operator_positions(node)
        .into_iter()
        .filter(|(_, operator, right)| {
            operator.kind_name() == "in" && matches!(right.kind_name(), "tuple" | "list" | "set")
        })
        .filter_map(|(left, _, right)| {
            string_values(right, parsed).map(|values| MembershipComparison { left, values })
        })
        .collect()
}

/// The generic type whose arguments are values, not types.
const LITERAL_TYPE: &str = "Literal";

/// Whether the subscript applies `Literal`, by that name or as an attribute such as
/// `typing.Literal`.
pub(super) fn is_literal_type(subscript: Node, parsed: &ParsedSource) -> bool {
    subscript.child_by_field_name("value").is_some_and(|value| {
        let name = match value.kind_name() {
            ATTRIBUTE => value.child_by_field_name("attribute"),
            _ => Some(value),
        };
        name.is_some_and(|name| parsed.text_of(name) == LITERAL_TYPE)
    })
}
