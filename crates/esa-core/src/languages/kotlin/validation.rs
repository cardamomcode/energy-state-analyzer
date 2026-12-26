//! # Kotlin validation
//!
//! What the Kotlin adapter knows about types in a signature, boolean literals, and check-only
//! validators.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::recovery::FUNCTION_BODY;
use crate::languages::validation_syntax::{GuardSyntax, extract};
use crate::languages::{BooleanLiteralPolarity, FunctionHead, GuardedValidation, TypedParameter};
use crate::traversal::{children, named_child_of_kind, named_children};

const IDENTIFIER: &str = "identifier";
pub const PARAMETER: &str = "parameter";
/// A parameter a lambda declares: a name with an optional type, like a property without a value.
const LAMBDA_PARAMETER: &str = "variable_declaration";
pub const CALL_EXPRESSION: &str = "call_expression";
const COLON: &str = ":";
/// The function a body calls first to declare a compiler contract.
const CONTRACT: &str = "contract";

static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &[FUNCTION_BODY, "block"],
    conditional: "if_expression",
    rejections: &["throw_expression"],
    return_kind: Some("return_expression"),
    failure_calls: &[],
    empty_values: &["Unit"],
    is_non_executable: |_| false,
    boolean_literal_value: boolean_literal_polarity,
    preserves_checked_information: has_narrowing_contract,
};

/// The polarity of a `true` or `false` token; `None` for any other node.
///
/// decision: the grammar has no boolean literal node; `true` and `false` are identifiers. Their
/// text decides, which is safe because both are hard keywords and cannot name anything.
/// invariant: a node is a boolean literal exactly when it has a polarity.
pub fn boolean_literal_polarity(
    node: Node,
    parsed: &ParsedSource,
) -> Option<BooleanLiteralPolarity> {
    if node.kind_name() != IDENTIFIER {
        return None;
    }
    match parsed.text_of(node).as_str() {
        "true" => Some(BooleanLiteralPolarity::True),
        "false" => Some(BooleanLiteralPolarity::False),
        _ => None,
    }
}

/// Whether a function body has a `contract { … }` call among its top-level statements.
///
/// decision: a contract carries the narrowing across the call, so a contracted validator is not
/// a plain boolean leak. The call is recognized by its callee, the identifier `contract`.
fn has_narrowing_contract(function: Node, _condition: Option<Node>, parsed: &ParsedSource) -> bool {
    let is_contract_call = |item: &Node| {
        item.kind_name() == CALL_EXPRESSION
            && named_children(*item).first().is_some_and(|callee| {
                callee.kind_name() == IDENTIFIER && parsed.text_of(*callee) == CONTRACT
            })
    };
    named_child_of_kind(function, FUNCTION_BODY)
        .and_then(|body| named_children(body).first().copied())
        .is_some_and(|block| named_children(block).iter().any(is_contract_call))
}

/// Whether a node is a parameter of a function or of a lambda. A `variable_declaration` is one
/// only in a lambda's parameter list: elsewhere it is a property or a destructured name.
fn is_declared_parameter(node: Node) -> bool {
    match node.kind_name() {
        PARAMETER => true,
        LAMBDA_PARAMETER => node
            .parent()
            .is_some_and(|list| list.kind_name() == "lambda_parameters"),
        _ => false,
    }
}

/// The name and type of a parameter that has both an identifier and a type among its children.
///
/// decision: a nullable type counts as well as a plain one, and the text keeps its generic
/// arguments and its `?`, so `String?` agrees with `String?` and never with `String`.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    if !is_declared_parameter(node) {
        return None;
    }
    let parts = children(node);
    let name = parts.iter().find(|part| part.kind_name() == IDENTIFIER)?;
    let stated = parts.iter().find(|part| {
        matches!(
            part.kind_name(),
            "user_type" | "nullable_type" | "function_type"
        )
    })?;
    Some(TypedParameter {
        name: parsed.text_of(*name),
        type_name: parsed.text_of(*stated),
        is_receiver: false,
    })
}

/// The declared return type of a function: what follows the first `:` among its own children.
///
/// decision: only the function's own children are read. A parameter's `:` sits deeper, inside
/// the parameter list, so it cannot be mistaken for the return type.
pub fn return_type(function: Node, parsed: &ParsedSource) -> Option<String> {
    let parts = children(function);
    let colon = parts.iter().position(|part| part.kind_name() == COLON)?;
    parts.get(colon + 1).map(|stated| parsed.text_of(*stated))
}

/// The rejecting guard a function consists of, when it is a check-only validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    extract(&GUARD_SYNTAX, head, parsed)
}

#[cfg(all(test, feature = "kotlin"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Kotlin, source).unwrap()
    }

    #[test]
    fn typed_parameters_keep_generic_arguments_and_the_nullable_marker() {
        let parsed = parse("fun f(a: String, b: List<Int>?, c: Int = 1): String? = a\n");
        let mut found = Vec::new();
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && let Some(parameter) = typed_parameter(node, &parsed)
            {
                found.push(format!("{}: {}", parameter.name, parameter.type_name));
            }
        }

        assert_eq!(found, ["a: String", "b: List<Int>?", "c: Int"]);

        let lambda = parse(
            "val f = { a: Int, b: String -> a }\nval g: Int = 1\nfun h() { val (x, y) = pair }\n",
        );
        let mut in_lambda = Vec::new();
        for step in walk(lambda.tree().root_node()) {
            if let Step::Enter(node) = step
                && let Some(parameter) = typed_parameter(node, &lambda)
            {
                in_lambda.push(format!("{}: {}", parameter.name, parameter.type_name));
            }
        }
        assert_eq!(
            in_lambda,
            ["a: Int", "b: String"],
            "a lambda's parameters, not a property or a destructured name"
        );

        let callback = parse("fun f(p: (Int, Int) -> Boolean) {}\n");
        let function_type = walk(callback.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node) => typed_parameter(node, &callback),
                Step::Leave(_) => None,
            })
            .map(|parameter| parameter.type_name)
            .collect::<Vec<_>>();
        assert_eq!(function_type, ["(Int, Int) -> Boolean"]);
        assert_eq!(
            return_type(first(&parsed, "function_declaration"), &parsed),
            Some("String?".to_owned())
        );
    }

    #[test]
    fn a_function_without_a_return_type_has_none() {
        let parsed = parse("fun f(a: String) {}\n");
        assert_eq!(
            return_type(first(&parsed, "function_declaration"), &parsed),
            None
        );
    }

    #[test]
    fn only_the_true_and_false_identifiers_are_boolean_literals() {
        let parsed = parse("val a = true\nval b = false\nval c = truthy\n");
        let mut found = Vec::new();
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && let Some(polarity) = boolean_literal_polarity(node, &parsed)
            {
                found.push(polarity);
            }
        }

        assert_eq!(
            found,
            [BooleanLiteralPolarity::True, BooleanLiteralPolarity::False]
        );
    }
}
