//! # C++ validation
//!
//! What the C++ adapter knows about types in a signature and about check-only validators.

use esa_grammars::{Node, ParsedSource};

use super::declarators::{find_descendant, find_kind, is_declarator_node, is_type_node, name_node};
use crate::languages::validation_syntax::{GuardSyntax, extract};
use crate::languages::{BooleanLiteralPolarity, FunctionHead, GuardedValidation, TypedParameter};
use crate::traversal::{Step, children, walk};

/// No signature annotation carries a narrowing in this language, so nothing but the shared
/// shapes preserves what a validator checked.
static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &["compound_statement"],
    conditional: "if_statement",
    rejections: &["throw_statement"],
    return_kind: Some("return_statement"),
    failure_calls: &[],
    empty_values: &[],
    is_non_executable: |_| false,
    boolean_literal_value: |node, _| boolean_literal_polarity(node),
    preserves_checked_information: |_, _, _| false,
};

/// The polarity of a `true` or `false` literal; `None` for any other node.
pub fn boolean_literal_polarity(node: Node) -> Option<BooleanLiteralPolarity> {
    match node.kind() {
        "true" => Some(BooleanLiteralPolarity::True),
        "false" => Some(BooleanLiteralPolarity::False),
        _ => None,
    }
}

/// The name and type of a parameter that has both a type and a declarator among its children.
///
/// decision: what the declarator adds around the name stays in the type, with whitespace
/// removed, so `int` and `int*` are different types and are not reported as interchangeable.
/// invariant: only the name itself is left out. The same text elsewhere in the declarator, as in
/// the array size of `int n[n_max]`, stays.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    let parts = children(node);
    let stated = parts.iter().find(|part| is_type_node(**part))?;
    let declarator = parts.iter().find(|part| is_declarator_node(part))?;
    let name = name_node(*declarator)?;
    let shape: String = walk(*declarator)
        .filter_map(|step| match step {
            Step::Enter(token) if token.child_count() == 0 && token.id() != name.id() => {
                Some(parsed.text_of(token))
            }
            _ => None,
        })
        .collect();
    Some(TypedParameter {
        type_name: parsed.text_of(*stated) + &shape,
        name: parsed.text_of(name),
    })
}

/// The return type of a function: its trailing return type when the declarator has one,
/// otherwise the type among the function's own children.
pub fn return_type(function: Node, parsed: &ParsedSource) -> Option<String> {
    let parts = children(function);
    let trailing = parts
        .iter()
        .find(|part| is_declarator_node(part))
        .and_then(|declarator| find_kind(*declarator, "trailing_return_type"));
    match trailing {
        Some(trailing) => find_descendant(trailing, is_type_node),
        None => parts.into_iter().find(|part| is_type_node(*part)),
    }
    .map(|stated| parsed.text_of(stated))
}

/// The rejecting guard a function consists of, when it is a check-only validator.
pub fn guarded_validation<'tree>(
    head: &FunctionHead<'tree>,
    parsed: &ParsedSource,
) -> Option<GuardedValidation<'tree>> {
    extract(&GUARD_SYNTAX, head, parsed)
}

#[cfg(test)]
mod tests {
    use esa_grammars::Grammar;

    use super::*;

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Cpp, source).unwrap()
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

    /// Every typed parameter of a source, as `type name`.
    fn parameters(source: &str) -> Vec<String> {
        let parsed = parse(source);
        crate::languages::cpp::declarators::parameters_of(first(&parsed, "function_definition"))
            .into_iter()
            .filter_map(|parameter| typed_parameter(parameter, &parsed))
            .map(|parameter| format!("{} {}", parameter.type_name, parameter.name))
            .collect()
    }

    #[test]
    fn a_parameter_keeps_what_its_declarator_adds_around_the_name_in_its_type() {
        assert_eq!(
            parameters(
                "void f(int a, int *b, const std::string &c, char d[4], unsigned long e = 1) {}"
            ),
            [
                "int a",
                "int* b",
                "std::string& c",
                "char[4] d",
                "unsigned long e"
            ]
        );
    }

    #[test]
    fn only_the_name_itself_is_left_out_of_the_type() {
        assert_eq!(
            parameters("void f(int n[n_max], int *p[p]) {}"),
            ["int[n_max] n", "int*[p] p"]
        );
    }

    #[test]
    fn an_unnamed_parameter_has_no_declarator_and_is_not_typed() {
        assert_eq!(parameters("void f(int, double x) {}"), ["double x"]);
    }

    fn returned(source: &str) -> Option<String> {
        let parsed = parse(source);
        return_type(first(&parsed, "function_definition"), &parsed)
    }

    #[test]
    fn a_trailing_return_type_wins_over_the_leading_type() {
        assert_eq!(
            returned("int f(int a) { return a; }"),
            Some("int".to_owned())
        );
        assert_eq!(
            returned("auto f(int a) -> std::string { return {}; }"),
            Some("std::string".to_owned())
        );
    }
}
