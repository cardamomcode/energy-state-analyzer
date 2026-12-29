//! # C++ written types
//!
//! Which class the code of a C++ file belongs to. A method can be written outside its class,
//! which it then names in its head.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::FUNCTION_DEFINITION;
use super::declarators::find_kind;
use super::structure::{class_name, is_class_definition};
use crate::languages::WrittenType;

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
