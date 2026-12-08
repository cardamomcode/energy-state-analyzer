//! # TypeScript validation
//!
//! What the TypeScript adapter knows about types in a signature and about check-only validators.

use super::IDENTIFIER;
use esa_grammars::{Node, ParsedSource};

use crate::languages::validation_syntax::{GuardSyntax, extract};
use crate::languages::{BooleanLiteralPolarity, FunctionHead, GuardedValidation, TypedParameter};
use crate::traversal::{children, named_children};

const TYPE_ANNOTATION: &str = "type_annotation";
const COLON: &str = ":";
pub const PARAMETER_KINDS: [&str; 2] = ["required_parameter", "optional_parameter"];
/// The method name of a class constructor.
const CONSTRUCTOR: &str = "constructor";

static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &["statement_block"],
    conditional: "if_statement",
    rejections: &["throw_statement"],
    return_kind: Some("return_statement"),
    failure_calls: &[],
    empty_values: &["undefined"],
    is_non_executable: |_| false,
    boolean_literal_value: |node, _| match node.kind() {
        "true" => Some(BooleanLiteralPolarity::True),
        "false" => Some(BooleanLiteralPolarity::False),
        _ => None,
    },
    preserves_checked_information: carries_narrowing,
};

/// decision: an `asserts` signature and an `x is T` type predicate carry the narrowing across the
/// call, so a validator declared with one is not a plain boolean leak. A constructor is left out
/// for the same reason: the object it builds is the evidence.
fn carries_narrowing(function: Node, _condition: Option<Node>, parsed: &ParsedSource) -> bool {
    named_children(function)
        .into_iter()
        .any(|part| match part.kind() {
            "asserts_annotation" | "type_predicate_annotation" => true,
            "property_identifier" => parsed.text_of(part) == CONSTRUCTOR,
            _ => false,
        })
}

/// The type a `type_annotation` child of `node` states: what follows its colon.
fn annotated_type(node: Node, parsed: &ParsedSource) -> Option<String> {
    let annotation = children(node)
        .into_iter()
        .find(|part| part.kind() == TYPE_ANNOTATION)?;
    children(annotation)
        .into_iter()
        .find(|part| part.kind() != COLON)
        .map(|stated| parsed.text_of(stated))
}

/// The name and type of a required or optional parameter that has both an identifier and a type
/// annotation among its children. A destructured parameter has no identifier and yields nothing.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    if !PARAMETER_KINDS.contains(&node.kind()) {
        return None;
    }
    let name = children(node)
        .into_iter()
        .find(|part| part.kind() == IDENTIFIER)?;
    Some(TypedParameter {
        name: parsed.text_of(name),
        type_name: annotated_type(node, parsed)?,
        is_receiver: false,
    })
}

/// The declared return type of a function.
///
/// decision: only the function's own children are read. A parameter's annotation sits deeper,
/// inside the parameter list, so it cannot be mistaken for the return type.
pub fn return_type(function: Node, parsed: &ParsedSource) -> Option<String> {
    annotated_type(function, parsed)
}

/// The rejecting guard a function consists of, when it is a check-only validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    extract(&GUARD_SYNTAX, head, parsed)
}

#[cfg(all(test, feature = "typescript"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    /// Every typed parameter of a TypeScript source, as `name: type`, then `-> type` for each
    /// function declaration with a return type.
    fn signature(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::TypeScript, source).unwrap();
        let mut found = Vec::new();
        for step in walk(parsed.tree().root_node()) {
            let Step::Enter(node) = step else { continue };
            if let Some(parameter) = typed_parameter(node, &parsed) {
                found.push(format!("{}: {}", parameter.name, parameter.type_name));
            }
            if node.kind() == "function_declaration"
                && let Some(returned) = return_type(node, &parsed)
            {
                found.push(format!("-> {returned}"));
            }
        }
        found
    }

    #[test]
    fn typed_parameters_are_read_with_their_types_whether_optional_or_defaulted() {
        assert_eq!(
            signature("function f(a: string, b?: number, c: Map<string, T> = m, d, { e }: P) {}"),
            ["a: string", "b: number", "c: Map<string, T>"]
        );
    }

    #[test]
    fn the_return_type_is_the_function_s_own_annotation_not_a_parameter_s() {
        assert_eq!(
            signature("function f(a: string): Promise<void> {}\nfunction g(b: number) {}"),
            ["-> Promise<void>", "a: string", "b: number"]
        );
    }
}
