//! # Rust callables
//!
//! What the Rust adapter knows about functions and closures: their parameters, their names, and
//! the types in a signature.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::structure::{AnonymousBindingScope, CallableRole};
use crate::languages::{CallableView, FunctionHead, TypedParameter};
use crate::traversal::named_children;

pub const FUNCTION_ITEM: &str = "function_item";
pub const SOURCE_FILE: &str = "source_file";
const IDENTIFIER: &str = "identifier";
const BODY: &str = "body";
/// The field of a function item that holds its parameters.
const PARAMETERS: &str = "parameters";

/// The body of a function, or the function itself when it has none.
fn body_of(node: Node) -> Node {
    node.child_by_field_name(BODY).unwrap_or(node)
}

const CLOSURE_EXPRESSION: &str = "closure_expression";
const LET_DECLARATION: &str = "let_declaration";

/// Whether a node is a named function definition: a function item, or a closure that is the
/// value of a `let`, `const` or `static` binding.
///
/// decision: a closure written inline, as a call argument or a return value, is no definition and
/// belongs to the function around it. One bound to a name is a function of its own, and is
/// analyzed as one wherever it is bound, at the module level or inside a function.
/// tradeoff: the branches of a bound closure are scored for the closure, not for the function
/// around it, so moving logic into a named closure lowers the outer function's complexity. A
/// named closure is an extraction with a name, and is read as one. It is a weaker one when it
/// captures and mutates outer state, which this does not weigh.
pub fn is_function_definition(node: Node) -> bool {
    match node.kind_name() {
        FUNCTION_ITEM => true,
        CLOSURE_EXPRESSION => node.parent().is_some_and(|binding| {
            (binding.kind_name() == LET_DECLARATION || VALUE_ITEMS.contains(&binding.kind_name()))
                && binding
                    .child_by_field_name("value")
                    .is_some_and(|value| value.id() == node.id())
        }),
        _ => false,
    }
}

/// One definition node is one function, measured over its body.
pub fn function_heads(node: Node) -> Vec<FunctionHead> {
    vec![FunctionHead {
        parameters_root: node,
        parameters: node.child_by_field_name(PARAMETERS),
        body: body_of(node),
    }]
}

/// The parameters of a function or closure. A closure's are every named child of its parameter
/// list; a function's are the `parameter` nodes, which leaves the receiver out.
fn parameters_of(node: Node) -> Vec<Node> {
    let Some(list) = node.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let all = named_children(list);
    if list.kind_name() == "closure_parameters" {
        all
    } else {
        all.into_iter()
            .filter(|child| child.kind_name() == "parameter")
            .collect()
    }
}

pub fn has_self_parameter(node: Node) -> bool {
    node.child_by_field_name("parameters").is_some_and(|list| {
        named_children(list)
            .iter()
            .any(|child| child.kind_name() == "self_parameter")
    })
}

/// The items whose value a module-level closure can be.
const VALUE_ITEMS: [&str; 2] = ["const_item", "static_item"];

/// Whether an item stands in a module: directly in the file, or in the body of a `mod`.
fn is_in_module(item: Node) -> bool {
    item.parent().is_some_and(|owner| {
        owner.kind_name() == SOURCE_FILE
            || owner
                .parent()
                .is_some_and(|module| module.kind_name() == "mod_item")
    })
}

/// The role and name of a closure. One that is the value of a `const` or `static` in a module
/// is bound there under the item's name, and is one of the module's functions. One that is the
/// value of a `let` is named after its pattern and is still a detail of the function it is in.
///
/// invariant: a module holds items, never a `let`, so a `let` is never a module-level binding.
fn closure_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let Some(binding) = node.parent() else {
        return (CallableRole::InlineAnonymous, None);
    };
    let name = |field: &str| {
        binding
            .child_by_field_name(field)
            .map(|name| parsed.text_of(name))
    };
    match binding.kind_name() {
        LET_DECLARATION => (CallableRole::InlineAnonymous, name("pattern")),
        kind if VALUE_ITEMS.contains(&kind) && is_in_module(binding) => (
            CallableRole::BoundAnonymous(AnonymousBindingScope::Module),
            name("name"),
        ),
        _ => (CallableRole::InlineAnonymous, None),
    }
}

/// Functions and closures, each measured over its `body` field.
pub fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name) = match node.kind_name() {
        FUNCTION_ITEM => {
            let name = node
                .child_by_field_name("name")
                .map(|name| parsed.text_of(name));
            (CallableRole::NamedDefinition, name)
        }
        CLOSURE_EXPRESSION => closure_binding(node, parsed),
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: body_of(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node),
        continues: false,
        more_bodies: Vec::new(),
    }]
}

/// The name and type of a parameter bound to a plain identifier. A destructuring pattern yields
/// nothing.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    let name = node
        .child_by_field_name("pattern")
        .filter(|pattern| pattern.kind_name() == IDENTIFIER)?;
    let stated = node.child_by_field_name("type")?;
    Some(TypedParameter {
        name: parsed.text_of(name),
        type_name: parsed.text_of(stated),
        is_receiver: false,
    })
}

const REFERENCE: char = '&';
const LIFETIME: char = '\'';
const MUTABLE: &str = "mut";

/// The type a reference refers to: `&str`, `&mut str`, and `&'a str` all give `str`. A type that
/// is not a reference is returned as it is.
///
/// decision: one level is removed. A reference to a reference is rare in a signature and is not
/// treated as the type at its end.
pub fn referenced_type(stated: &str) -> &str {
    let Some(borrowed) = stated.strip_prefix(REFERENCE) else {
        return stated;
    };
    let borrowed = borrowed.trim_start();
    let unnamed = match borrowed.strip_prefix(LIFETIME) {
        Some(lifetime) => lifetime
            .find(char::is_whitespace)
            .map_or("", |end| lifetime[end..].trim_start()),
        None => borrowed,
    };
    match unnamed.strip_prefix(MUTABLE) {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => unnamed,
    }
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    /// The role and name of every closure in the source, in order.
    fn closures(source: &str) -> Vec<(CallableRole, Option<String>)> {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        walk(parsed.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node) if node.kind_name() == CLOSURE_EXPRESSION => {
                    Some(closure_binding(node, &parsed))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_closure_is_bound_in_a_module_by_a_const_or_static_and_never_by_a_let() {
        let module = CallableRole::BoundAnonymous(AnonymousBindingScope::Module);
        let named = |name: &str| Some(name.to_owned());
        assert_eq!(
            closures(
                "const DOUBLE: fn(i32) -> i32 = |x| x * 2;\nmod inner { static HALVE: fn(i32) -> i32 = |x| x / 2; }\n"
            ),
            [(module, named("DOUBLE")), (module, named("HALVE"))]
        );
        assert_eq!(
            closures(
                "fn f() { let add = |x: i32| x + 1; const LOCAL: fn(i32) -> i32 = |x| x; run(|| 1); }\n"
            ),
            [
                (CallableRole::InlineAnonymous, named("add")),
                (CallableRole::InlineAnonymous, None),
                (CallableRole::InlineAnonymous, None),
            ]
        );
    }

    #[test]
    fn a_reference_gives_the_type_it_refers_to() {
        for stated in ["&str", "&mut str", "&'a str", "&'a mut str", "& str"] {
            assert_eq!(referenced_type(stated), "str", "{stated}");
        }
        assert_eq!(referenced_type("String"), "String");
        assert_eq!(referenced_type("&&str"), "&str");
        assert_eq!(referenced_type("&mutable::T"), "mutable::T");
    }
}
