//! # C++ structure
//!
//! What the C++ adapter knows about a file's structure: its includes, its classes, the role of a
//! lambda, and what is static or constant.

use esa_grammars::{Node, ParsedSource};

use super::declarators::{declarator_name, is_type_node, parameter_list_of, parameters_of};
use crate::languages::structure::{AnonymousBindingScope, CallableRole, ImportInfo, ImportKind};
use crate::languages::{CallableView, FunctionHead};
use crate::traversal::{children, named_children};

const FIELD_DECLARATION: &str = "field_declaration";
const FIELD_DECLARATION_LIST: &str = "field_declaration_list";
const DECLARATION: &str = "declaration";
const STATIC: &str = "static";
/// The qualifiers that make a declaration a constant.
const CONSTANT_QUALIFIERS: [&str; 2] = ["const", "constexpr"];
/// The node kinds that name an included file.
const INCLUDE_PATH_KINDS: [&str; 3] = ["system_lib_string", "string_literal", "identifier"];

fn has_parent_of_kind(node: Node, kind: &str) -> bool {
    node.parent().is_some_and(|parent| parent.kind() == kind)
}

/// Whether a node is a field declaration directly in a class body.
fn is_class_field(node: Node) -> bool {
    node.kind() == FIELD_DECLARATION && has_parent_of_kind(node, FIELD_DECLARATION_LIST)
}

fn declared_name(owner: Node, parsed: &ParsedSource) -> Option<String> {
    owner
        .child_by_field_name("declarator")
        .and_then(|declarator| declarator_name(declarator, parsed))
}

/// The role and name of a lambda: bound when it initializes a class field or a variable declared
/// directly in the file, inline otherwise.
///
/// invariant: a lambda that initializes a local variable is inline, but keeps the variable's
/// name.
pub fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let member = CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember);
    match node.parent() {
        Some(field) if is_class_field(field) => (member, declared_name(field, parsed)),
        Some(declarator)
            if declarator.kind() == "init_declarator"
                && declarator
                    .child_by_field_name("value")
                    .is_some_and(|value| value.id() == node.id()) =>
        {
            let role = match declarator.parent() {
                Some(declaration)
                    if declaration.kind() == DECLARATION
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
        if candidate.kind() == FIELD_DECLARATION_LIST {
            return false;
        }
    }
    false
}

/// Whether a node has a direct child of the kind `specifier` that holds one of the keyword
/// tokens `keywords`. A keyword token's kind is its spelling.
fn has_keyword(node: Node, specifier: &str, keywords: &[&str]) -> bool {
    children(node).into_iter().any(|child| {
        child.kind() == specifier
            && children(child)
                .into_iter()
                .any(|token| keywords.contains(&token.kind()))
    })
}

/// Whether a node names a constant: an enumerator, or a declaration or field qualified `const`
/// or `constexpr`.
pub fn is_explicit_constant(node: Node, _: &ParsedSource) -> bool {
    match node.kind() {
        "enumerator" => true,
        DECLARATION | FIELD_DECLARATION => {
            has_keyword(node, "type_qualifier", &CONSTANT_QUALIFIERS)
        }
        _ => false,
    }
}

/// What an `#include` brings in: a header, named without its angle brackets or quotes.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let source = children(node)
        .into_iter()
        .find(|child| INCLUDE_PATH_KINDS.contains(&child.kind()))
        .map_or_else(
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
    matches!(node.kind(), "class_specifier" | "struct_specifier")
        && children(node)
            .into_iter()
            .any(|child| child.kind() == FIELD_DECLARATION_LIST)
}

pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    children(node)
        .into_iter()
        .find(|child| matches!(child.kind(), "type_identifier" | "qualified_identifier"))
        .map(|name| parsed.text_of(name))
}

/// The types of a class's base clause, each as written.
pub fn base_class_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "base_class_clause")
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
    let (role, binding_name) = match node.kind() {
        "function_definition" => (CallableRole::NamedDefinition, declared_name(node, parsed)),
        "lambda_expression" => anonymous_binding(node, parsed),
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node.child_by_field_name("body").unwrap_or(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node),
    }]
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
        let constant = |source: &str, kind: &str| {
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
