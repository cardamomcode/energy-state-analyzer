//! # Rust callables
//!
//! What the Rust adapter knows about functions and closures: their parameters, their names, and
//! the types in a signature.

use esa_grammars::{Node, ParsedSource};

use crate::languages::structure::{AnonymousBindingScope, CallableRole};
use crate::languages::{CallableView, FunctionHead, TypedParameter};
use crate::traversal::named_children;

pub const FUNCTION_ITEM: &str = "function_item";
pub const SOURCE_FILE: &str = "source_file";
const IDENTIFIER: &str = "identifier";
const BODY: &str = "body";

/// The body of a function, or the function itself when it has none.
fn body_of(node: Node) -> Node {
    node.child_by_field_name(BODY).unwrap_or(node)
}

/// The statements of a function's body.
pub fn body_items(node: Node) -> Vec<Node> {
    named_children(body_of(node))
}

/// One definition node is one function, measured over its body.
pub fn function_heads(node: Node) -> Vec<FunctionHead> {
    vec![FunctionHead {
        parameters_root: node,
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
    if list.kind() == "closure_parameters" {
        all
    } else {
        all.into_iter()
            .filter(|child| child.kind() == "parameter")
            .collect()
    }
}

pub fn has_self_parameter(node: Node) -> bool {
    node.child_by_field_name("parameters").is_some_and(|list| {
        named_children(list)
            .iter()
            .any(|child| child.kind() == "self_parameter")
    })
}

/// The role and name of a closure: named after the pattern of the `let` it is directly in, and
/// bound only when that `let` stands directly in the file.
fn closure_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let Some(binding) = node
        .parent()
        .filter(|parent| parent.kind() == "let_declaration")
    else {
        return (CallableRole::InlineAnonymous, None);
    };
    let name = binding
        .child_by_field_name("pattern")
        .map(|pattern| parsed.text_of(pattern));
    let at_file_level = binding
        .parent()
        .is_some_and(|owner| owner.kind() == SOURCE_FILE);
    let role = if at_file_level {
        CallableRole::BoundAnonymous(AnonymousBindingScope::Module)
    } else {
        CallableRole::InlineAnonymous
    };
    (role, name)
}

/// Functions and closures, each measured over its `body` field.
pub fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name) = match node.kind() {
        FUNCTION_ITEM => {
            let name = node
                .child_by_field_name("name")
                .map(|name| parsed.text_of(name));
            (CallableRole::NamedDefinition, name)
        }
        "closure_expression" => closure_binding(node, parsed),
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: body_of(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node),
    }]
}

/// The name and type of a parameter bound to a plain identifier. A destructuring pattern yields
/// nothing.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    let name = node
        .child_by_field_name("pattern")
        .filter(|pattern| pattern.kind() == IDENTIFIER)?;
    let stated = node.child_by_field_name("type")?;
    Some(TypedParameter {
        name: parsed.text_of(name),
        type_name: parsed.text_of(stated),
    })
}
