//! # F# error handling
//!
//! Reads a `try … with` or `try … finally` as an error boundary.

use esa_grammars::{Node, NodeKind};

use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::{child_of_kind, children, is_comment, named_children};

const RULES: &str = "rules";
const RULE: &str = "rule";
/// The first named child of a computation expression is its builder, such as `task`.
const BUILDER_CHILDREN: usize = 1;

/// The nodes that stand in for a node that is only scaffolding, or `None` when the node is one
/// item of work.
///
/// decision: bindings, sequences, rule lists, and computation-expression builders are
/// scaffolding, and a builder counts as its body. A function defined in the body is one item
/// and is not looked into.
fn expansion(node: Node) -> Option<Vec<Node>> {
    match node.kind_name() {
        "declaration_expression" | "sequential_expression" | RULES => Some(named_children(node)),
        "ce_expression" => Some(
            named_children(node)
                .into_iter()
                .skip(BUILDER_CHILDREN)
                .collect(),
        ),
        _ => None,
    }
}

/// The logical items of work under each of `roots`, in source order. An application, a
/// conditional, a loop, and a match rule are each one item.
///
/// invariant: a comment is not an item of work; see `recovery_syntax`.
fn items_of<'tree>(roots: &[Node<'tree>]) -> Vec<Node<'tree>> {
    let mut found = Vec::new();
    let mut pending: Vec<Node> = roots.iter().rev().copied().collect();
    while let Some(next) = pending.pop() {
        match expansion(next) {
            Some(parts) => pending.extend(parts.into_iter().rev()),
            None if is_comment(next) => {}
            None => found.push(next),
        }
    }
    found
}

/// What follows the `->` of a match rule: everything the handler does.
fn rule_body(rule: Node) -> Vec<Node> {
    children(rule)
        .into_iter()
        .skip_while(|child| child.kind_name() != "->")
        .skip(1)
        .collect()
}

/// A `try … with`: the work before the rules is protected, and each rule is one handler.
fn handled<'tree>(
    node: Node<'tree>,
    parts: &[Node<'tree>],
    rules: usize,
) -> ErrorHandlingRegion<'tree> {
    let (protected, recovery) = parts.split_at(rules);
    ErrorHandlingRegion {
        anchor: node,
        protected_items: items_of(protected),
        recovery_bodies: recovery
            .iter()
            .flat_map(|part| named_children(*part))
            .filter(|rule| rule.kind_name() == RULE)
            .map(|rule| RecoveryBody {
                anchor: rule,
                items: rule_body(rule),
                is_cleanup: false,
            })
            .collect(),
    }
}

/// A `try … finally`: the first expression is protected and the second is the cleanup, which is
/// reported at the `finally` keyword.
fn cleaned_up<'tree>(
    node: Node<'tree>,
    parts: &[Node<'tree>],
) -> Option<ErrorHandlingRegion<'tree>> {
    let [protected, cleanup, ..] = parts else {
        return None;
    };
    let keyword = child_of_kind(node, "finally");
    Some(ErrorHandlingRegion {
        anchor: node,
        protected_items: items_of(&[*protected]),
        recovery_bodies: vec![RecoveryBody {
            anchor: keyword.unwrap_or(*cleanup),
            items: vec![*cleanup],
            is_cleanup: true,
        }],
    })
}

/// The error boundary a `try` expression forms.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind_name() != "try_expression" {
        return None;
    }
    let parts = named_children(node);
    match parts.iter().position(|part| part.kind_name() == RULES) {
        Some(rules) => Some(handled(node, &parts, rules)),
        None => cleaned_up(node, &parts),
    }
}

#[cfg(all(test, feature = "fsharp"))]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::traversal::{Step, walk};

    /// The first error boundary of a source as `(protected items, whether each recovery body
    /// is a cleanup, the kind of each recovery body's anchor)`.
    fn region(source: &str) -> (usize, Vec<bool>, Vec<String>) {
        let parsed = ParsedSource::parse(Grammar::FSharp, source).unwrap();
        let found = walk(parsed.tree().root_node())
            .find_map(|step| match step {
                Step::Enter(node) => error_handling_region(node),
                Step::Leave(_) => None,
            })
            .unwrap();
        let bodies = &found.recovery_bodies;
        (
            found.protected_items.len(),
            bodies.iter().map(|body| body.is_cleanup).collect(),
            bodies
                .iter()
                .map(|body| body.anchor.kind_name().to_owned())
                .collect(),
        )
    }

    #[test]
    fn each_rule_of_a_handler_is_one_recovery_body() {
        let source = "let load path =\n    try\n        open path\n        read path\n    with\n    | :? IOException ->\n        log 1\n        log 2\n    | _ ->\n        reraise ()\n";
        assert_eq!(
            region(source),
            (
                2,
                vec![false, false],
                vec!["rule".to_owned(), "rule".to_owned()]
            )
        );
    }

    #[test]
    fn a_cleanup_is_one_body_at_the_finally_keyword() {
        let source = "let save path =\n    try\n        write path\n    finally\n        close 1\n        close 2\n";
        assert_eq!(region(source), (1, vec![true], vec!["finally".to_owned()]));
    }
}
