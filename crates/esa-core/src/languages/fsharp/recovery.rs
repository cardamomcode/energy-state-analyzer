//! # F# error handling
//!
//! Reads a `try … with` or `try … finally` as an error boundary, and a function body as its
//! logical items of work.

use esa_grammars::Node;

use super::declarations::FUNCTION_DEFINITION;
use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::{children, is_comment, named_children};

const RULES: &str = "rules";
const RULE: &str = "rule";
const EQUALS: &str = "=";
/// The first named child of a computation expression is its builder, such as `task`.
const BUILDER_CHILDREN: usize = 1;

/// The nodes that stand in for a node that is only scaffolding, or `None` when the node is one
/// item of work.
///
/// decision: bindings, sequences, rule lists, and computation-expression builders are
/// scaffolding. A definition counts as what follows its `=`, and a builder as its body, so an
/// asynchronous function has the same denominator as a synchronous one.
fn expansion(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "declaration_expression" | "sequential_expression" | RULES => Some(named_children(node)),
        FUNCTION_DEFINITION => Some(
            children(node)
                .into_iter()
                .skip_while(|child| child.kind() != EQUALS)
                .filter(|child| child.kind() != EQUALS)
                .collect(),
        ),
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

pub fn logical_items(node: Node) -> Vec<Node> {
    items_of(&[node])
}

/// What follows the `->` of a match rule: everything the handler does.
fn rule_body(rule: Node) -> Vec<Node> {
    children(rule)
        .into_iter()
        .skip_while(|child| child.kind() != "->")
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
        protected_body: protected.to_vec(),
        protected_items: items_of(protected),
        recovery_items: items_of(recovery),
        recovery_bodies: recovery
            .iter()
            .flat_map(|part| named_children(*part))
            .filter(|rule| rule.kind() == RULE)
            .map(|rule| RecoveryBody {
                anchor: rule,
                items: rule_body(rule),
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
    let keyword = children(node)
        .into_iter()
        .find(|child| child.kind() == "finally");
    Some(ErrorHandlingRegion {
        anchor: node,
        protected_body: vec![*protected],
        protected_items: logical_items(*protected),
        recovery_items: logical_items(*cleanup),
        recovery_bodies: vec![RecoveryBody {
            anchor: keyword.unwrap_or(*cleanup),
            items: vec![*cleanup],
        }],
    })
}

/// The error boundary a `try` expression forms.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind() != "try_expression" {
        return None;
    }
    let parts = named_children(node);
    match parts.iter().position(|part| part.kind() == RULES) {
        Some(rules) => Some(handled(node, &parts, rules)),
        None => cleaned_up(node, &parts),
    }
}

#[cfg(test)]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::traversal::{Step, walk};

    /// The first error boundary of a source as `(protected items, recovery items, the kind of
    /// each recovery body's anchor)`.
    fn region(source: &str) -> (usize, usize, Vec<String>) {
        let parsed = ParsedSource::parse(Grammar::FSharp, source).unwrap();
        let found = walk(parsed.tree().root_node())
            .find_map(|step| match step {
                Step::Enter(node) => error_handling_region(node),
                Step::Leave(_) => None,
            })
            .unwrap();
        let anchors = found
            .recovery_bodies
            .iter()
            .map(|body| body.anchor.kind().to_owned())
            .collect();
        (
            found.protected_items.len(),
            found.recovery_items.len(),
            anchors,
        )
    }

    #[test]
    fn each_rule_of_a_handler_is_one_recovery_item_and_one_body() {
        let source = "let load path =\n    try\n        open path\n        read path\n    with\n    | :? IOException ->\n        log 1\n        log 2\n    | _ ->\n        reraise ()\n";
        assert_eq!(
            region(source),
            (2, 2, vec!["rule".to_owned(), "rule".to_owned()])
        );
    }

    #[test]
    fn a_cleanup_is_one_body_at_the_finally_keyword_and_its_statements_are_the_items() {
        let source = "let save path =\n    try\n        write path\n    finally\n        close 1\n        close 2\n";
        assert_eq!(region(source), (1, 2, vec!["finally".to_owned()]));
    }

    #[test]
    fn a_definition_counts_as_what_follows_its_equals_and_a_builder_as_its_body() {
        let parsed = ParsedSource::parse(
            Grammar::FSharp,
            "let run () =\n    task {\n        let! a = first ()\n        second a\n        return a\n    }\n",
        )
        .unwrap();
        let definition = walk(parsed.tree().root_node())
            .find_map(|step| match step {
                Step::Enter(node) if node.kind() == FUNCTION_DEFINITION => Some(node),
                _ => None,
            })
            .unwrap();
        assert_eq!(logical_items(definition).len(), 3);
    }
}
