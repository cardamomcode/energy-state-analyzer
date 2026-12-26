//! # C# structure
//!
//! What the C# adapter knows about a file's structure: its `using` directives, its types, the
//! role of a lambda or anonymous method, and what is static or constant.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::validation::PARAMETER;
use super::{ANONYMOUS_FUNCTION_KINDS, NAMED_FUNCTION_KINDS};
use crate::languages::structure::{AnonymousBindingScope, CallableRole, ImportInfo, ImportKind};
use crate::traversal::{child_of_kind, children, named_children};

const VARIABLE_DECLARATOR: &str = "variable_declarator";
const DECLARATION_LIST: &str = "declaration_list";
const FIELD_DECLARATION: &str = "field_declaration";
const STATIC: &str = "static";
const CONST: &str = "const";

/// The parameters of a callable: those of its parameter list, or the single parameter of a lambda
/// written without parentheses.
pub fn parameters_of(node: Node) -> Vec<Node> {
    match node.child_by_field_name("parameters") {
        Some(single) if single.kind_name() == "implicit_parameter" => vec![single],
        Some(list) => children(list)
            .into_iter()
            .filter(|child| child.kind_name() == PARAMETER)
            .collect(),
        None => Vec::new(),
    }
}

/// Whether a node is a named function definition: a method, constructor or local function, or a
/// lambda or anonymous method that initializes a variable or a field.
///
/// decision: one written inline, as an argument or a returned value, is no definition and belongs
/// to the function around it. One bound to a variable is a function of its own, in a field or
/// in a local.
/// tradeoff: only a lambda that is the direct initializer of a declarator is bound. One inside
/// parentheses, a cast, `?:` or `??`, or one that initializes a property or an event, is inline
/// and part of the function around it.
/// tradeoff: a bound lambda is an extraction with a name, so logic moved into one no longer
/// counts toward the complexity of the function around it. A lambda that captures and mutates
/// outer state is a weaker extraction, and this does not weigh that.
pub fn is_function_definition(node: Node) -> bool {
    let kind = node.kind_name();
    NAMED_FUNCTION_KINDS.contains(&kind)
        || (ANONYMOUS_FUNCTION_KINDS.contains(&kind)
            && node
                .parent()
                .is_some_and(|parent| parent.kind_name() == VARIABLE_DECLARATOR))
}

/// The role and name of a lambda or anonymous method: bound when it initializes a field of a
/// type, inline otherwise.
///
/// invariant: one that initializes a local variable is inline, but keeps the variable's name.
/// C# has no module level, so there is no module binding.
/// decision: the role says where the binding is visible, for the structure of the type: a field
/// is part of what the type offers, a local is a detail of its method. `is_function_definition`
/// is wider on purpose: any lambda bound to a variable is a function of its own.
pub fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let Some(declarator) = node
        .parent()
        .filter(|parent| parent.kind_name() == VARIABLE_DECLARATOR)
    else {
        return (CallableRole::InlineAnonymous, None);
    };
    let name = declarator
        .child_by_field_name("name")
        .map(|name| parsed.text_of(name));
    let is_class_member = declarator
        .parent()
        .and_then(|declaration| declaration.parent())
        .filter(|field| field.kind_name() == FIELD_DECLARATION)
        .and_then(|field| field.parent())
        .is_some_and(|owner| owner.kind_name() == DECLARATION_LIST);
    let role = if is_class_member {
        CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember)
    } else {
        CallableRole::InlineAnonymous
    };
    (role, name)
}

/// Whether a node's direct children include the modifier `keyword`.
///
/// invariant: a modifier is a `modifier` node that holds one keyword token, whose kind is its
/// spelling. The tree is asked, and no text is compared.
fn has_modifier(node: Node, keyword: &str) -> bool {
    children(node).into_iter().any(|child| {
        child.kind_name() == "modifier"
            && children(child)
                .into_iter()
                .any(|token| token.kind_name() == keyword)
    })
}

/// Whether a callable, or a declaration it sits in below the nearest type body, is `static`.
///
/// invariant: the search goes outward from the callable and stops at the first declaration list,
/// which is itself still tested.
pub fn is_static_method(node: Node, _: &ParsedSource) -> bool {
    for candidate in std::iter::successors(Some(node), |candidate| candidate.parent()) {
        if has_modifier(candidate, STATIC) {
            return true;
        }
        if candidate.kind_name() == DECLARATION_LIST {
            return false;
        }
    }
    false
}

/// Whether a node names a constant: an enum member's value or a `const` field declaration.
///
/// decision: a member names its value only. Its attributes are not covered, so their numbers stay
/// visible.
pub fn is_explicit_constant(node: Node, _: &ParsedSource) -> bool {
    is_enum_member_value(node) || node.kind_name() == FIELD_DECLARATION && has_modifier(node, CONST)
}

/// Whether a node is the `value` of an enum member declaration.
fn is_enum_member_value(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind_name() == "enum_member_declaration"
            && parent
                .child_by_field_name("value")
                .is_some_and(|value| value.id() == node.id())
    })
}

/// What a `using` directive brings in: the namespace its last named child spells, as a module.
///
/// invariant: an alias (`using A = B.C;`) and a `using static` are read the same way, by their
/// last named child.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let source = named_children(node)
        .last()
        .map_or_else(|| parsed.text_of(node), |name| parsed.text_of(*name));
    vec![ImportInfo {
        kind: ImportKind::Module,
        source,
        bindings: Vec::new(),
    }]
}

/// A class, struct, record, or interface.
pub fn is_class_definition(node: Node) -> bool {
    matches!(
        node.kind_name(),
        "class_declaration" | "struct_declaration" | "record_declaration" | "interface_declaration"
    )
}

pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    node.child_by_field_name("name")
        .map(|name| parsed.text_of(name))
}

/// The entries of a type's base list, each as written, generic arguments included.
pub fn base_class_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    child_of_kind(node, "base_list")
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .map(|base| parsed.text_of(base))
        .collect()
}

#[cfg(all(test, feature = "csharp"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::CSharp, source).unwrap()
    }

    #[test]
    fn a_using_directive_imports_the_namespace_it_ends_with_as_a_module() {
        let source_of = |source: &str| {
            let parsed = parse(source);
            let info = import_info(first(&parsed, "using_directive"), &parsed).remove(0);
            assert_eq!((info.kind, info.bindings.len()), (ImportKind::Module, 0));
            info.source
        };

        assert_eq!(source_of("using System.Text;"), "System.Text");
        assert_eq!(source_of("using static System.Math;"), "System.Math");
        assert_eq!(source_of("using J = Newtonsoft.Json;"), "Newtonsoft.Json");
    }

    fn binding(source: &str) -> (CallableRole, Option<String>) {
        let parsed = parse(source);
        anonymous_binding(first(&parsed, "lambda_expression"), &parsed)
    }

    #[test]
    fn a_lambda_that_initializes_a_field_is_a_bound_class_member() {
        assert_eq!(
            binding("class C { Func<int, int> f = x => x; }"),
            (
                CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember),
                Some("f".to_owned())
            )
        );
    }

    #[test]
    fn a_lambda_in_a_local_is_inline_but_named_and_an_argument_is_neither() {
        assert_eq!(
            binding("class C { void M() { Func<int, int> g = x => x; } }"),
            (CallableRole::InlineAnonymous, Some("g".to_owned()))
        );
        assert_eq!(
            binding("class C { void M() { Run(x => x); } }"),
            (CallableRole::InlineAnonymous, None)
        );
    }

    #[test]
    fn a_method_is_static_by_its_own_modifier_and_a_lambda_by_its_field_s() {
        let is_static = |source: &str, kind: &'static str| {
            let parsed = parse(source);
            is_static_method(first(&parsed, kind), &parsed)
        };

        assert!(is_static(
            "class C { public /* shared */ static async void M() {} }",
            "method_declaration"
        ));
        assert!(!is_static(
            "class C { void M() { var word = \"static\"; } }",
            "method_declaration"
        ));
        assert!(is_static(
            "class C { static void M() {} }",
            "method_declaration"
        ));
        assert!(is_static(
            "class C { static Func<int> f = () => 1; }",
            "lambda_expression"
        ));
        assert!(!is_static(
            "static class C { void M() {} }",
            "method_declaration"
        ));
    }

    #[test]
    fn classes_structs_records_and_interfaces_are_types_with_their_base_list_as_written() {
        for (source, kind) in [
            ("class A : B, IC<int> {}", "class_declaration"),
            ("struct A : B, IC<int> {}", "struct_declaration"),
            ("record A : B, IC<int> {}", "record_declaration"),
            ("interface A : B, IC<int> {}", "interface_declaration"),
        ] {
            let parsed = parse(source);
            let node = first(&parsed, kind);
            assert!(is_class_definition(node));
            assert_eq!(class_name(node, &parsed), Some("A".to_owned()));
            assert_eq!(base_class_names(node, &parsed), ["B", "IC<int>"]);
        }
    }

    #[test]
    fn an_enum_member_names_its_value_and_not_its_attribute_arguments() {
        let parsed = parse("enum E { [Display(Order = 57)] A = 1 << 30 }");

        assert!(is_explicit_constant(
            first(&parsed, "binary_expression"),
            &parsed
        ));
        assert!(!is_explicit_constant(
            first(&parsed, "attribute_list"),
            &parsed
        ));
        assert!(!is_explicit_constant(
            first(&parsed, "enum_member_declaration"),
            &parsed
        ));
    }

    #[test]
    fn a_const_field_is_an_explicit_constant_and_a_readonly_one_is_not() {
        let constant = |source: &str| {
            let parsed = parse(source);
            is_explicit_constant(first(&parsed, FIELD_DECLARATION), &parsed)
        };

        assert!(constant("class C { const int Limit = 30; }"));
        assert!(!constant("class C { static readonly int Limit = 30; }"));
    }
}
