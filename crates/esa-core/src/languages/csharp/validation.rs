//! # C# validation
//!
//! What the C# adapter knows about types in a signature and about check-only validators.

use esa_grammars::{Node, ParsedSource};

use super::structure::parameters_of;
use crate::languages::validation_syntax::{GuardSyntax, extract};
use crate::languages::{BooleanLiteralPolarity, FunctionHead, GuardedValidation, TypedParameter};
use crate::traversal::{Step, named_children, walk};

pub const PARAMETER: &str = "parameter";
pub const BOOLEAN_LITERAL: &str = "boolean_literal";
const IDENTIFIER: &str = "identifier";
const ATTRIBUTE_LIST: &str = "attribute_list";
/// The attribute that tells the compiler a parameter is not null when the method returns a given
/// value, by its short name; the `Attribute` suffix and a namespace in front are optional.
const NOT_NULL_WHEN: &str = "NotNullWhen";
const ATTRIBUTE_SUFFIX: &str = "Attribute";

static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &["block"],
    conditional: "if_statement",
    rejections: &["throw_statement"],
    return_kind: Some("return_statement"),
    failure_calls: &[],
    empty_values: &[],
    is_non_executable: |_| false,
    boolean_literal_value: |node, parsed| {
        if node.kind() != BOOLEAN_LITERAL {
            return None;
        }
        match parsed.text_of(node).as_str() {
            "true" => Some(BooleanLiteralPolarity::True),
            "false" => Some(BooleanLiteralPolarity::False),
            _ => None,
        }
    },
    preserves_checked_information: carries_narrowing,
};

fn is_not_null_when_attribute(node: Node, parsed: &ParsedSource) -> bool {
    node.kind() == "attribute"
        && node.child_by_field_name("name").is_some_and(|name| {
            let name = parsed.text_of(name);
            let short = name.strip_suffix(ATTRIBUTE_SUFFIX).unwrap_or(&name);
            short == NOT_NULL_WHEN
                || short
                    .strip_suffix(NOT_NULL_WHEN)
                    .is_some_and(|qualifier| qualifier.ends_with('.'))
        })
}

/// Whether any identifier inside `condition` is spelled `name`.
fn references(condition: Node, name: &str, parsed: &ParsedSource) -> bool {
    walk(condition).any(|step| {
        matches!(step, Step::Enter(node) if node.kind() == IDENTIFIER && parsed.text_of(node) == name)
    })
}

/// Whether a parameter is annotated `[NotNullWhen(…)]` and the guard's condition mentions it.
fn is_narrowed_by(condition: Node, parameter: Node, parsed: &ParsedSource) -> bool {
    let Some(name) = parameter.child_by_field_name("name") else {
        return false;
    };
    named_children(parameter)
        .into_iter()
        .filter(|part| part.kind() == ATTRIBUTE_LIST)
        .flat_map(named_children)
        .any(|attribute| is_not_null_when_attribute(attribute, parsed))
        && references(condition, &parsed.text_of(name), parsed)
}

/// decision: a `[NotNullWhen(…)]` parameter carries the narrowing across the call, but only for
/// that parameter. The guard must test it, so an annotation on an unrelated parameter cannot
/// hide a discarded check. A constructor is left out as well: the object it builds is the
/// evidence.
fn carries_narrowing(function: Node, condition: Option<Node>, parsed: &ParsedSource) -> bool {
    function.kind() == "constructor_declaration"
        || condition.is_some_and(|condition| {
            parameters_of(function)
                .into_iter()
                .any(|parameter| is_narrowed_by(condition, parameter, parsed))
        })
}

/// The modifier that makes a parameter the receiver of an extension method.
const THIS: &str = "this";
const MODIFIER: &str = "modifier";

/// Whether a parameter is the receiver of an extension method: `this string text`.
///
/// tradeoff: the grammar gives a parameter's modifier a `modifier` node without a token below
/// it, so the keyword is read from the node's text; a declaration's modifier holds a token.
fn is_extension_receiver(parameter: Node, parsed: &ParsedSource) -> bool {
    named_children(parameter)
        .into_iter()
        .any(|part| part.kind() == MODIFIER && parsed.text_of(part) == THIS)
}

/// The name and type of a parameter, read from its `name` and `type` fields, so an attribute
/// list (`[NotNull] string s`) or a modifier (`ref int x`, `this T self`) in front is neither.
///
/// invariant: the `this` parameter of an extension method is the receiver; a call writes it in
/// front of the dot.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    if node.kind() != PARAMETER {
        return None;
    }
    Some(TypedParameter {
        name: parsed.text_of(node.child_by_field_name("name")?),
        type_name: parsed.text_of(node.child_by_field_name("type")?),
        is_receiver: is_extension_receiver(node, parsed),
    })
}

/// The return type of a method declaration: its first named child that is neither a modifier nor
/// an attribute list. Constructors, local functions, and lambdas have none.
pub fn return_type(function: Node, parsed: &ParsedSource) -> Option<String> {
    if function.kind() != "method_declaration" {
        return None;
    }
    named_children(function)
        .into_iter()
        .find(|part| !matches!(part.kind(), MODIFIER | ATTRIBUTE_LIST))
        .map(|stated| parsed.text_of(stated))
}

/// The rejecting guard a function consists of, when it is a check-only validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    extract(&GUARD_SYNTAX, head, parsed)
}

#[cfg(all(test, feature = "csharp"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::CSharp, source).unwrap()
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

    #[test]
    fn a_parameter_is_read_as_its_type_then_its_name_and_a_method_states_its_return_type() {
        let parsed = parse(
            "class C { public static List<int> M(string a, int? b = null) { return null; } }",
        );
        let mut found = Vec::new();
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && let Some(parameter) = typed_parameter(node, &parsed)
            {
                found.push(format!("{} {}", parameter.type_name, parameter.name));
            }
        }

        assert_eq!(found, ["string a", "int? b"]);
        assert_eq!(
            return_type(first(&parsed, "method_declaration"), &parsed),
            Some("List<int>".to_owned())
        );
    }

    #[test]
    fn a_constructor_has_no_return_type() {
        let parsed = parse("class C { C(int a) {} }");
        assert_eq!(
            return_type(first(&parsed, "constructor_declaration"), &parsed),
            None
        );
    }

    #[test]
    fn the_not_null_when_attribute_is_recognized_with_a_suffix_or_a_namespace() {
        let recognized = |name: &str| {
            let parsed = parse(&format!(
                "class C {{ bool M([{name}(true)] string s) {{ return true; }} }}"
            ));
            is_not_null_when_attribute(first(&parsed, "attribute"), &parsed)
        };

        for name in [
            "NotNullWhen",
            "NotNullWhenAttribute",
            "System.Diagnostics.CodeAnalysis.NotNullWhen",
            "CodeAnalysis.NotNullWhenAttribute",
        ] {
            assert!(recognized(name), "{name}");
        }
        for name in ["MaybeNullWhen", "XNotNullWhen", "NotNull"] {
            assert!(!recognized(name), "{name}");
        }
    }
}
