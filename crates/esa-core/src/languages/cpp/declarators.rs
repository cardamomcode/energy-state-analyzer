//! # C++ declarators
//!
//! What the C++ adapter knows about declarations. A declarator is recursive: the name of a
//! parameter or function sits inside pointer, reference, array, and function wrappers. So the
//! type specifier and the declarator are read separately; there is no flat `type name` pair.

use esa_grammars::{Node, ParsedSource};

use crate::traversal::{Step, children, walk};

pub const PARAMETER_LIST: &str = "parameter_list";
pub const PARAMETER_KINDS: [&str; 3] = [
    "parameter_declaration",
    "optional_parameter_declaration",
    "variadic_parameter_declaration",
];
/// The node kinds that state a type.
const TYPE_KINDS: [&str; 8] = [
    "primitive_type",
    "sized_type_specifier",
    "type_identifier",
    "qualified_identifier",
    "template_type",
    "placeholder_type_specifier",
    "decltype",
    "dependent_type",
];
/// The node kinds that can carry a declared name or a nested declarator.
const DECLARATOR_KINDS: [&str; 7] = [
    "identifier",
    "field_identifier",
    "pointer_declarator",
    "reference_declarator",
    "array_declarator",
    "function_declarator",
    "parenthesized_declarator",
];
const NAME_KINDS: [&str; 2] = ["identifier", "field_identifier"];

pub fn is_type_node(node: Node) -> bool {
    TYPE_KINDS.contains(&node.kind())
}

pub fn is_declarator_node(node: &Node) -> bool {
    DECLARATOR_KINDS.contains(&node.kind())
}

/// The first node that satisfies `predicate`, in source order, `root` included.
pub fn find_descendant<'tree>(
    root: Node<'tree>,
    predicate: impl Fn(Node) -> bool,
) -> Option<Node<'tree>> {
    walk(root).find_map(|step| match step {
        Step::Enter(node) if predicate(node) => Some(node),
        _ => None,
    })
}

/// The first node of the kind `kind` at or below `root`.
pub fn find_kind<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    find_descendant(root, |node| node.kind() == kind)
}

pub fn name_node(declarator: Node) -> Option<Node> {
    find_descendant(declarator, |node| NAME_KINDS.contains(&node.kind()))
}

/// The name a declarator declares: its first identifier, however deeply wrapped.
pub fn declarator_name(declarator: Node, parsed: &ParsedSource) -> Option<String> {
    name_node(declarator).map(|name| parsed.text_of(name))
}

/// The field of a function definition or a lambda that holds its declarator.
const DECLARATOR_FIELD: &str = "declarator";

/// The parameter list of a function definition or a lambda: the first one in its declarator.
///
/// invariant: only the declarator is searched. A parameter list in the return type, such as that
/// of `std::function<bool(int, int)>`, or in the body is another callable's, and a lambda without
/// a declarator (`[] { … }`) has no parameters.
/// invariant: in a declarator that returns a function pointer, `int (*f(int a))(int b)`, the
/// function's own list `(int a)` comes first in source order.
pub fn parameter_list_of(node: Node) -> Option<Node> {
    node.child_by_field_name(DECLARATOR_FIELD)
        .and_then(|declarator| find_kind(declarator, PARAMETER_LIST))
}

/// The parameters of a function definition or a lambda, one node each.
///
/// invariant: a lambda's captures are not in a parameter list and do not count.
pub fn parameters_of(node: Node) -> Vec<Node> {
    parameter_list_of(node)
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|child| PARAMETER_KINDS.contains(&child.kind()))
        .collect()
}

#[cfg(all(test, feature = "cpp"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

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

    #[test]
    fn a_function_s_name_is_found_through_pointer_and_function_declarators() {
        let parsed = parse("int *lookup(int key) { return nullptr; }");
        let declarator = first(&parsed, "function_definition")
            .child_by_field_name("declarator")
            .unwrap();

        assert_eq!(
            declarator_name(declarator, &parsed),
            Some("lookup".to_owned())
        );
    }

    /// How many parameters the first function definition of a source has.
    fn function_parameters(source: &str) -> usize {
        let parsed = parse(source);
        parameters_of(first(&parsed, "function_definition")).len()
    }

    /// How many parameters the first lambda of a source has.
    fn lambda_parameters(source: &str) -> usize {
        let parsed = parse(source);
        parameters_of(first(&parsed, "lambda_expression")).len()
    }

    #[test]
    fn parameters_come_from_the_declarator_and_not_from_the_return_type_or_the_body() {
        assert_eq!(
            function_parameters(
                "std::function<bool(int, int)> make(int a, int b, int c) { return nullptr; }"
            ),
            3
        );
        assert_eq!(
            function_parameters("int *lookup(int key) { return nullptr; }"),
            1
        );
        assert_eq!(
            function_parameters("int (*pick(int a))(int b, int c) { return nullptr; }"),
            1
        );
        assert_eq!(
            function_parameters("void each(void (*visit)(int, int), int count) {}"),
            2
        );
        assert_eq!(
            lambda_parameters("auto f = [] { return g([](int a, int b) { return a; }); };"),
            0,
            "a lambda without a declarator takes nothing"
        );
        assert_eq!(
            lambda_parameters("auto f = [x](int a, int b) { return a; };"),
            2
        );
    }
}
