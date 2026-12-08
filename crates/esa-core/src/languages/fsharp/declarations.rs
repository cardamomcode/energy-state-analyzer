//! # F# declarations
//!
//! What the F# adapter knows about declarations: the heads of a function definition, function
//! expressions, their parameters, the types written in a signature, and `open`.

use esa_grammars::{Node, ParsedSource};

use crate::languages::structure::{AnonymousBindingScope, CallableRole, ImportInfo, ImportKind};
use crate::languages::{CallableView, FunctionHead, TypedParameter};
use crate::traversal::{Step, children, named_children, nearest_child_of_kind, walk};

pub const FUNCTION_DEFINITION: &str = "function_or_value_defn";
pub const FUNCTION_EXPRESSION: &str = "fun_expression";
pub const ARGUMENT_PATTERNS: &str = "argument_patterns";
/// The head of a function definition: its name and its parameters.
const FUNCTION_HEAD: &str = "function_declaration_left";
const TYPED_PATTERN: &str = "typed_pattern";
const EQUALS: &str = "=";
const COLON: &str = ":";
/// The children of an argument list that are parameters.
const PARAMETER_KINDS: [&str; 2] = ["long_identifier", TYPED_PATTERN];

fn is_function_head(node: &Node) -> bool {
    node.kind() == FUNCTION_HEAD
}

/// The first node below `node`, in source order, of the given kind.
fn first_descendant<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    walk(node).find_map(|step| match step {
        Step::Enter(below) if below != node && below.kind() == kind => Some(below),
        _ => None,
    })
}

/// The parameters written in the first argument list below a definition or function expression.
fn parameters_of(node: Node) -> Vec<Node> {
    first_descendant(node, ARGUMENT_PATTERNS)
        .map(|list| {
            children(list)
                .into_iter()
                .filter(|child| PARAMETER_KINDS.contains(&child.kind()))
                .collect()
        })
        .unwrap_or_default()
}

/// The first identifier below a declaration head, which is the name it binds.
fn binding_name_in(node: Node, parsed: &ParsedSource) -> Option<String> {
    first_descendant(node, "identifier").map(|name| parsed.text_of(name))
}

/// Whether a definition is a function and not a plain value.
///
/// decision: the definition kind also covers `let x = …` and `let! x = …`, which have a value
/// head. Only a definition with a function head counts, so a binding inside a function body is
/// never taken for a nested function.
/// invariant: a nested `let` or `let!` adds no callable, no nesting level, and no complexity.
pub fn is_function_definition(node: Node) -> bool {
    node.kind() == FUNCTION_DEFINITION && children(node).iter().any(is_function_head)
}

/// The body of the head at `index` among a definition's children: the node directly after the
/// first `=` that follows the head. A type annotation may sit between the two.
fn body_after<'tree>(siblings: &[Node<'tree>], index: usize) -> Option<Node<'tree>> {
    let after = &siblings[index + 1..];
    let equals = after.iter().position(|child| child.kind() == EQUALS)?;
    after.get(equals + 1).copied()
}

/// One logical function per head of a definition.
///
/// decision: `let rec f … and g …` parses as one definition with several heads, each with its
/// own parameters and body. Each head becomes its own function, so the second head's parameters
/// are analyzed and the heads' comparisons are not attributed to one function.
/// invariant: a definition with one head yields one function that spans the whole definition.
pub fn function_heads(definition: Node) -> Vec<FunctionHead> {
    let siblings = children(definition);
    let heads: Vec<usize> = siblings
        .iter()
        .enumerate()
        .filter(|(_, child)| is_function_head(child))
        .map(|(index, _)| index)
        .collect();
    if heads.len() <= 1 {
        return vec![FunctionHead {
            parameters_root: definition,
            parameters: nearest_child_of_kind(definition, ARGUMENT_PATTERNS),
            body: definition,
        }];
    }
    heads
        .into_iter()
        .map(|index| FunctionHead {
            parameters_root: siblings[index],
            parameters: nearest_child_of_kind(siblings[index], ARGUMENT_PATTERNS),
            body: body_after(&siblings, index).unwrap_or(definition),
        })
        .collect()
}

fn is_last_named_child(owner: Node, node: Node) -> bool {
    named_children(owner).last() == Some(&node)
}

/// The role and name of a function expression, from what it is the direct value of.
///
/// decision: aliases are not resolved. A function expression is bound only as the whole value
/// of a member or of a `let` that stands directly in the file.
fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let inline = (CallableRole::InlineAnonymous, None);
    let Some(owner) = node.parent() else {
        return inline;
    };
    match owner.kind() {
        "method_or_prop_defn" if is_last_named_child(owner, node) => (
            CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember),
            binding_name_in(owner, parsed),
        ),
        FUNCTION_DEFINITION => {
            let name = children(owner)
                .into_iter()
                .find(|child| child.kind() == "value_declaration_left")
                .and_then(|head| binding_name_in(head, parsed));
            let is_whole_value = owner.child_by_field_name("body") == Some(node);
            // A definition sits in a declaration expression, which sits in the file.
            let at_file_level = owner
                .parent()
                .and_then(|declaration| declaration.parent())
                .is_some_and(|file| file.kind() == "file");
            if is_whole_value && at_file_level {
                (
                    CallableRole::BoundAnonymous(AnonymousBindingScope::Module),
                    name,
                )
            } else {
                (CallableRole::InlineAnonymous, name)
            }
        }
        _ => inline,
    }
}

/// Function definitions, one view per head, and function expressions.
pub fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    if is_function_definition(node) {
        return function_heads(node)
            .into_iter()
            .map(|head| CallableView {
                anchor: head.parameters_root,
                body: head.body,
                return_type_root: node,
                role: CallableRole::NamedDefinition,
                binding_name: binding_name_in(head.parameters_root, parsed),
                parameters: parameters_of(head.parameters_root),
            })
            .collect();
    }
    if node.kind() != FUNCTION_EXPRESSION {
        return Vec::new();
    }
    let (role, binding_name) = anonymous_binding(node, parsed);
    vec![CallableView {
        anchor: node,
        body: named_children(node).last().copied().unwrap_or(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node),
    }]
}

/// The name and type of a parameter written `name: type`.
///
/// decision: the type is whatever node follows the `:`, so `string option` and `Map<string, int>`
/// are read whole. Such a text is never a primitive name, and so separates two neighbors of the
/// same primitive type.
pub fn typed_parameter(node: Node, parsed: &ParsedSource) -> Option<TypedParameter> {
    if node.kind() != TYPED_PATTERN {
        return None;
    }
    let parts = children(node);
    let name = parts
        .iter()
        .find(|part| part.kind() == "identifier_pattern")?;
    let colon = parts.iter().position(|part| part.kind() == COLON)?;
    let stated = parts.get(colon + 1)?;
    Some(TypedParameter {
        name: parsed.text_of(*name),
        type_name: parsed.text_of(*stated),
        is_receiver: false,
    })
}

/// The return type written between a function's head and its `=`.
///
/// decision: only a `:` that is a direct child between the head and the `=` is trusted. The
/// grammar sometimes folds the annotation into the last parameter, and reading it from there
/// would report a parameter's type as the return type.
pub fn return_type(node: Node, parsed: &ParsedSource) -> Option<String> {
    if node.kind() != FUNCTION_DEFINITION {
        return None;
    }
    let parts = children(node);
    let head = parts.iter().position(is_function_head)?;
    let equals = parts.iter().position(|part| part.kind() == EQUALS)?;
    let colon = parts
        .iter()
        .position(|part| part.kind() == COLON)
        .filter(|colon| *colon > head && *colon < equals)?;
    parts.get(colon + 1).map(|stated| parsed.text_of(*stated))
}

/// The module an `open` brings into scope.
///
/// decision: `open X.Y` makes every public name of the module available unqualified, so it is a
/// scope operation and binds no single name.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let source = children(node)
        .into_iter()
        .find(|child| child.kind() == "long_identifier")
        .unwrap_or(node);
    vec![ImportInfo {
        kind: ImportKind::ScopeOpen,
        source: parsed.text_of(source),
        bindings: Vec::new(),
    }]
}

#[cfg(all(test, feature = "fsharp"))]
mod tests {
    use super::super::tests::lines;
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::primitive_obsession::primitive_obsession;
    use crate::detectors::test_support::fsharp_findings;
    use crate::options::{Options, Thresholds};

    const MUTUALLY_RECURSIVE: &str = "module M\n\nlet rec isEven (n: int) (m: int) =\n    if n = 0 && m = 0 then true else isOdd (n - 1) m\n\nand isOdd (a: string) (b: string) =\n    match a with\n    | \"x\" -> false\n    | \"y\" -> true\n    | _ -> isEven 1 2\n\nlet pick kind =\n    match kind with\n    | A -> 1\n    | B -> 2\n\nlet handler = fun (x: int) (y: int) -> if x > y || x = y then x else y\n";

    #[test]
    fn each_head_of_a_recursive_definition_is_its_own_function() {
        let options = Options {
            cyclomatic: Thresholds { medium: 0, high: 9 },
            ..Options::default()
        };
        let measured: Vec<(usize, i64)> = fsharp_findings(cyclomatic, MUTUALLY_RECURSIVE, &options)
            .into_iter()
            .map(|finding| (finding.line, finding.number()))
            .collect();
        // The two heads, a match without a fallback rule, and the function expression. The
        // rules of both matches are flat: `isOdd` has one outcome, and `pick` has that and
        // the unmatched path.
        assert_eq!(measured, [(2, 3), (5, 1), (11, 2), (16, 3)]);
    }

    #[test]
    fn the_parameters_of_every_head_are_checked() {
        assert_eq!(lines(primitive_obsession, MUTUALLY_RECURSIVE), [2, 5]);
    }
}
