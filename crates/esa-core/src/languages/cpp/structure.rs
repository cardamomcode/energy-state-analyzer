//! # C++ structure
//!
//! What the C++ adapter knows about a file's structure: its includes, its classes, the role of a
//! lambda, and what is static or constant.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::FUNCTION_DEFINITION;
use super::declarators::{
    declarator_name, find_kind, is_type_node, parameter_list_of, parameters_of,
};
use crate::languages::structure::{
    AnonymousBindingScope, CallableRole, ImportInfo, ImportKind, WrittenType,
};
use crate::languages::{CallableView, FunctionHead};
use crate::traversal::{child_of_kind, children, named_children};

const INIT_DECLARATOR: &str = "init_declarator";
const LAMBDA_EXPRESSION: &str = "lambda_expression";
const FIELD_DECLARATION: &str = "field_declaration";
const FIELD_DECLARATION_LIST: &str = "field_declaration_list";
const DECLARATION: &str = "declaration";
const STATIC: &str = "static";
/// The qualifiers that make a declaration a constant.
const CONSTANT_QUALIFIERS: [&str; 2] = ["const", "constexpr"];

fn has_parent_of_kind(node: Node, kind: &str) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind_name() == kind)
}

/// Whether a node is a field declaration directly in a class body.
fn is_class_field(node: Node) -> bool {
    node.kind_name() == FIELD_DECLARATION && has_parent_of_kind(node, FIELD_DECLARATION_LIST)
}

fn declared_name(owner: Node, parsed: &ParsedSource) -> Option<String> {
    owner
        .child_by_field_name("declarator")
        .and_then(|declarator| declarator_name(declarator, parsed))
}

/// Whether a node is the value that initializes the variable a declarator declares.
fn is_initializer_of(declarator: Node, node: Node) -> bool {
    declarator.kind_name() == INIT_DECLARATOR
        && declarator
            .child_by_field_name("value")
            .is_some_and(|value| value.id() == node.id())
}

/// Whether a node is a named function definition: a function definition, or a lambda that
/// initializes a variable or a class field.
///
/// decision: a lambda written inline, as an argument or a returned value, is no definition and
/// belongs to the function around it. One bound to a variable is a function of its own, in a
/// local, at the top of a file, or in a class.
/// tradeoff: only a lambda that is the direct initializer of a declarator, or a class field's
/// default, is bound. One in parentheses, a cast, or `?:` is inline.
/// tradeoff: a bound lambda is an extraction with a name, so logic moved into one no longer
/// counts toward the complexity of the function around it. A lambda that captures and mutates
/// outer state is a weaker extraction, and this does not weigh that.
pub fn is_function_definition(node: Node) -> bool {
    match node.kind_name() {
        FUNCTION_DEFINITION => true,
        LAMBDA_EXPRESSION => node
            .parent()
            .is_some_and(|parent| is_class_field(parent) || is_initializer_of(parent, node)),
        _ => false,
    }
}

/// The role and name of a lambda: bound when it initializes a class field or a variable declared
/// directly in the file, inline otherwise.
///
/// invariant: a lambda that initializes a local variable is inline, but keeps the variable's
/// name.
/// decision: the role says where the binding is visible, for the structure of the file: a
/// file-level variable or a class field is part of what it offers, a local is a detail of its
/// function. `is_function_definition` is wider on purpose: any lambda bound to a variable is a
/// function of its own.
pub fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let member = CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember);
    match node.parent() {
        Some(field) if is_class_field(field) => (member, declared_name(field, parsed)),
        Some(declarator) if is_initializer_of(declarator, node) => {
            let role = match declarator.parent() {
                Some(declaration)
                    if declaration.kind_name() == DECLARATION
                        && has_parent_of_kind(declaration, "translation_unit") =>
                {
                    CallableRole::BoundAnonymous(AnonymousBindingScope::Module)
                }
                Some(field) if is_class_field(field) => member,
                _ => CallableRole::InlineAnonymous,
            };
            (role, declared_name(declarator, parsed))
        }
        _ => (CallableRole::InlineAnonymous, None),
    }
}

/// Whether a callable, or a declaration it sits in below the nearest class body, is `static`.
///
/// invariant: the search goes outward from the callable and stops at the first class body, which
/// is itself still tested.
/// invariant: `static` is a storage-class specifier whose keyword token has the kind `static`.
/// The tree is asked, and no text is compared.
pub fn is_static_method(node: Node, _: &ParsedSource) -> bool {
    for candidate in std::iter::successors(Some(node), |candidate| candidate.parent()) {
        if has_keyword(candidate, "storage_class_specifier", &[STATIC]) {
            return true;
        }
        if candidate.kind_name() == FIELD_DECLARATION_LIST {
            return false;
        }
    }
    false
}

/// Whether a node has a direct child of the kind `specifier` that holds one of the keyword
/// tokens `keywords`. A keyword token's kind is its spelling.
fn has_keyword(node: Node, specifier: &str, keywords: &[&str]) -> bool {
    children(node).into_iter().any(|child| {
        child.kind_name() == specifier
            && children(child)
                .into_iter()
                .any(|token| keywords.contains(&token.kind_name()))
    })
}

/// Whether a node names a constant: an enumerator, or a declaration or field qualified `const`
/// or `constexpr`.
pub fn is_explicit_constant(node: Node, _: &ParsedSource) -> bool {
    match node.kind_name() {
        "enumerator" => true,
        DECLARATION | FIELD_DECLARATION => {
            has_keyword(node, "type_qualifier", &CONSTANT_QUALIFIERS)
        }
        _ => false,
    }
}

/// What an `#include` brings in: a header, named without its angle brackets or quotes.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let source = node.child_by_field_name("path").map_or_else(
        || parsed.text_of(node),
        |path| {
            parsed
                .text_of(path)
                .trim_matches(['<', '>', '"'])
                .to_owned()
        },
    );
    vec![ImportInfo {
        kind: ImportKind::Header,
        source,
        bindings: Vec::new(),
    }]
}

/// A class or struct with a body. A forward declaration is not a definition.
pub fn is_class_definition(node: Node) -> bool {
    matches!(node.kind_name(), "class_specifier" | "struct_specifier")
        && children(node)
            .into_iter()
            .any(|child| child.kind_name() == FIELD_DECLARATION_LIST)
}

pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    node.child_by_field_name("name")
        .map(|name| parsed.text_of(name))
}

/// The names a function definition states before its own, the outermost first: `ns` and `Store`
/// for `void ns::Store::put() {}`. A template's arguments are left out.
fn qualifiers(definition: Node, parsed: &ParsedSource) -> Vec<String> {
    let mut names = Vec::new();
    let mut declared = definition
        .child_by_field_name("declarator")
        .and_then(|declarator| find_kind(declarator, "function_declarator"))
        .and_then(|function| function.child_by_field_name("declarator"));
    while let Some(qualified) = declared.filter(|node| node.kind_name() == "qualified_identifier") {
        if let Some(scope) = qualified.child_by_field_name("scope") {
            let name = scope.child_by_field_name("name").unwrap_or(scope);
            names.push(parsed.text_of(name));
        }
        declared = qualified.child_by_field_name("name");
    }
    names
}

/// The names of the namespaces and classes around a node, the outermost first. One without a
/// name is left out.
fn names_around(node: Node, parsed: &ParsedSource) -> Vec<String> {
    let mut names: Vec<String> = std::iter::successors(node.parent(), Node::parent)
        .filter(|around| {
            around.kind_name() == "namespace_definition" || is_class_definition(*around)
        })
        .filter_map(|around| around.child_by_field_name("name"))
        .map(|name| parsed.text_of(name))
        .collect();
    names.reverse();
    names
}

/// Whether a class is known by its name throughout the file. A class in a function is not, and
/// neither is a class without a name or a specialization of a template, `Box<int>`.
fn is_known_by_name(class: Node) -> bool {
    let is_local = std::iter::successors(class.parent(), Node::parent)
        .any(|around| around.kind_name() == FUNCTION_DEFINITION);
    !is_local
        && class
            .child_by_field_name("name")
            .is_some_and(|name| name.kind_name() == "type_identifier")
}

/// The types a class, or a function that names its class in its head, puts its contents in, the
/// innermost first.
///
/// decision: a class is known by its path, so that a method written outside it, or in a file
/// without it, `void Store::put() {}`, belongs to the same type as its other methods.
/// tradeoff: a qualifier that names a namespace is taken for a type too, since the file may not
/// say which it is. A call without the qualifier sees such a function only from another one
/// written with it.
pub fn types_written_by(node: Node, parsed: &ParsedSource) -> Vec<WrittenType> {
    let own_names = match node.kind_name() {
        FUNCTION_DEFINITION => qualifiers(node, parsed),
        _ if !is_class_definition(node) => Vec::new(),
        _ if !is_known_by_name(node) => return vec![WrittenType::Node(node.id())],
        _ => class_name(node, parsed).into_iter().collect(),
    };
    let mut path = names_around(node, parsed);
    let outer = path.len();
    path.extend(own_names);
    (outer + 1..=path.len())
        .rev()
        .map(|length| WrittenType::Path(path[..length].join("::")))
        .collect()
}

/// The types of a class's base clause, each as written.
pub fn base_class_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    child_of_kind(node, "base_class_clause")
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|base| is_type_node(*base))
        .map(|base| parsed.text_of(base))
        .collect()
}

/// One definition node is one function. Its parameters are those of its own declarator.
pub fn function_heads(node: Node) -> Vec<FunctionHead> {
    vec![FunctionHead {
        parameters_root: node,
        parameters: parameter_list_of(node),
        body: node,
    }]
}

/// Function definitions and lambdas, each measured over its `body` field.
pub fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name) = match node.kind_name() {
        FUNCTION_DEFINITION => (CallableRole::NamedDefinition, declared_name(node, parsed)),
        LAMBDA_EXPRESSION => anonymous_binding(node, parsed),
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node.child_by_field_name("body").unwrap_or(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node, parsed),
        continues: false,
        more_bodies: Vec::new(),
    }]
}

#[cfg(all(test, feature = "cpp"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Cpp, source).unwrap()
    }

    #[test]
    fn an_include_is_a_header_named_without_brackets_or_quotes() {
        let source_of = |source: &str| {
            let parsed = parse(source);
            let info = import_info(first(&parsed, "preproc_include"), &parsed).remove(0);
            assert_eq!(info.kind, ImportKind::Header);
            info.source
        };

        assert_eq!(source_of("#include <vector>\n"), "vector");
        assert_eq!(source_of("#include \"util/log.hpp\"\n"), "util/log.hpp");
    }

    fn binding(source: &str) -> (CallableRole, Option<String>) {
        let parsed = parse(source);
        anonymous_binding(first(&parsed, "lambda_expression"), &parsed)
    }

    #[test]
    fn a_lambda_bound_in_the_file_or_a_class_is_bound_and_named() {
        assert_eq!(
            binding("auto twice = [](int x) { return x * 2; };"),
            (
                CallableRole::BoundAnonymous(AnonymousBindingScope::Module),
                Some("twice".to_owned())
            )
        );
        assert_eq!(
            binding("struct S { std::function<int()> get = [] { return 1; }; };"),
            (
                CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember),
                Some("get".to_owned())
            )
        );
    }

    #[test]
    fn a_lambda_in_a_local_is_inline_but_named_and_an_argument_is_neither() {
        assert_eq!(
            binding("void f() { auto g = [] { return 1; }; }"),
            (CallableRole::InlineAnonymous, Some("g".to_owned()))
        );
        assert_eq!(
            binding("void f() { run([] { return 1; }); }"),
            (CallableRole::InlineAnonymous, None)
        );
    }

    #[test]
    fn a_class_or_struct_with_a_body_is_a_definition_and_names_its_bases() {
        let parsed = parse("class A : public B, private ns::C<int> { int x; };");
        let class = first(&parsed, "class_specifier");

        assert!(is_class_definition(class));
        assert_eq!(class_name(class, &parsed), Some("A".to_owned()));
        assert_eq!(base_class_names(class, &parsed), ["B", "ns::C<int>"]);
    }

    #[test]
    fn a_forward_declaration_is_not_a_class_definition() {
        let parsed = parse("struct S;\nstruct T { int x; };");
        assert!(!is_class_definition(first(&parsed, "struct_specifier")));
    }

    #[test]
    fn enumerators_and_const_or_constexpr_declarations_are_explicit_constants() {
        let constant = |source: &str, kind: &'static str| {
            let parsed = parse(source);
            is_explicit_constant(first(&parsed, kind), &parsed)
        };

        assert!(constant("enum E { A = 3 };", "enumerator"));
        assert!(constant(
            "void f() { const int limit = 30; }",
            "declaration"
        ));
        assert!(constant(
            "struct S { static constexpr int limit = 30; };",
            "field_declaration"
        ));
        assert!(!constant("void f() { int limit = 30; }", "declaration"));
    }

    #[test]
    fn a_member_function_is_static_by_its_own_specifier() {
        let is_static = |source: &str| {
            let parsed = parse(source);
            is_static_method(first(&parsed, "function_definition"), &parsed)
        };

        assert!(is_static("struct S { static int f() { return 1; } };"));
        assert!(is_static(
            "struct S { inline /* shared */ static int f() { return 1; } };"
        ));
        assert!(!is_static(
            "struct S { int f() { const char* word = \"static\"; return 1; } };"
        ));
        assert!(!is_static("struct S { int f() { return 1; } };"));
    }
}
