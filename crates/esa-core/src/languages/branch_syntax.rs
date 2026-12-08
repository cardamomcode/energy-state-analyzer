//! # Branch syntax
//!
//! The branches of a conditional, read the same way from every grammar: what runs when the
//! condition holds, and each alternative after it. And the body of a loop.

use esa_grammars::Node;

use super::LanguageAdapter;
use crate::traversal::{has_kind, is_comment, named_children};

/// Field names under which grammars store the condition of a conditional.
const CONDITION_FIELDS: [&str; 2] = ["condition", "guard"];
/// What grammars call an `else if` written as a clause of its conditional.
const ELIF_KINDS: [&str; 2] = ["elif_clause", "elif_expression"];
/// Field names under which an `else if` clause stores what runs when it holds.
const ELIF_BODY_FIELDS: [&str; 2] = ["consequence", "then"];
const ELSE_CLAUSE: &str = "else_clause";

/// The tested expression of a node of one of the kinds `conditionals`, read from the field
/// `field`; `None` for any other node.
pub fn condition_of<'tree>(
    node: Node<'tree>,
    conditionals: &[&str],
    field: &str,
) -> Option<Node<'tree>> {
    conditionals
        .contains(&node.kind())
        .then(|| node.child_by_field_name(field))
        .flatten()
}

/// The parts of a conditional after its condition: what runs when it holds, then its
/// alternatives.
fn parts(node: Node) -> Vec<Node> {
    let condition = CONDITION_FIELDS
        .iter()
        .find_map(|field| node.child_by_field_name(field));
    named_children(node)
        .into_iter()
        .filter(|part| Some(*part) != condition && !is_comment(*part))
        .collect()
}

/// One alternative of a conditional: a body, or the conditional of an `else if`.
enum Alternative<'tree> {
    Body(Node<'tree>),
    ElseIf(Node<'tree>),
}

/// What an alternative holds. An `else` clause is read as what is inside it, and an `elif`
/// clause as what runs when it holds.
fn alternatives<'tree>(language: &LanguageAdapter, part: Node<'tree>) -> Vec<Alternative<'tree>> {
    let classify = |node: Node<'tree>| {
        if has_kind(node, language.kinds.if_statement) {
            Alternative::ElseIf(node)
        } else {
            Alternative::Body(node)
        }
    };
    if ELIF_KINDS.contains(&part.kind()) {
        return ELIF_BODY_FIELDS
            .iter()
            .find_map(|field| part.child_by_field_name(field))
            .map(Alternative::Body)
            .into_iter()
            .collect();
    }
    if part.kind() == ELSE_CLAUSE {
        return named_children(part)
            .into_iter()
            .filter(|inner| !is_comment(*inner))
            .map(classify)
            .collect();
    }
    vec![classify(part)]
}

/// The branches of a conditional and of every `else if` after it, in source order, and the
/// conditionals of those `else if`s.
///
/// invariant: the first part after the condition is a branch even when it is itself a
/// conditional (`if a if b x else y else z`); only an alternative continues the chain.
/// invariant: a conditional without an alternative has one branch.
pub fn chain_branches<'tree>(
    language: &LanguageAdapter,
    conditional: Node<'tree>,
) -> (Vec<Node<'tree>>, Vec<Node<'tree>>) {
    let mut branches = Vec::new();
    let mut continued = Vec::new();
    let mut pending = vec![conditional];
    while let Some(node) = pending.pop() {
        let mut parts = parts(node).into_iter();
        branches.extend(parts.next());
        for alternative in parts.flat_map(|part| alternatives(language, part)) {
            match alternative {
                Alternative::Body(body) => branches.push(body),
                Alternative::ElseIf(next) => {
                    continued.push(next);
                    pending.push(next);
                }
            }
        }
    }
    (branches, continued)
}

/// The field under which most grammars store the body of a loop.
const BODY_FIELD: &str = "body";

/// The body of a loop: what its `body` field holds, else its block, else its last part.
///
/// decision: three readings in this order cover every grammar without a hook. Most name the
/// field. Kotlin has a block child and no field, also in a `do … while`, where the body is not
/// last. F# has neither, and what a `for` or `while` runs is its last part.
pub fn loop_body<'tree>(language: &LanguageAdapter, node: Node<'tree>) -> Option<Node<'tree>> {
    let parts: Vec<Node> = named_children(node)
        .into_iter()
        .filter(|part| !is_comment(*part))
        .collect();
    node.child_by_field_name(BODY_FIELD)
        .or_else(|| {
            parts
                .iter()
                .copied()
                .find(|part| has_kind(*part, language.kinds.block))
        })
        .or_else(|| parts.last().copied())
}
