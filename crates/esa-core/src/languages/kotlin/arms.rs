//! # Kotlin arms
//!
//! What the adapter says about the arms of a multi-way decision: its `when` entries, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{ELSE, WHEN_ENTRY, WHEN_EXPRESSION};
use crate::languages::{Arm, ArmSyntax, Dispatch};
use crate::traversal::{has_token, named_children};

/// What makes the body of a `when` entry one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["block", "parenthesized_expression"],
    terminators: &[],
    steps: &["property_declaration"],
    chains: &[],
};

/// The entries of a `when`: the body of an entry is what follows its conditions. An input can
/// match none unless an `else` entry catches it.
///
/// decision: without a subject (`when { x > 1 -> … }`) every entry is guarded. Its conditions
/// are expressions to evaluate, as in an `if` chain, and not patterns over one value.
/// invariant: the `else` entry is the one that starts with the `else` keyword, so the word in a
/// string, a comment, or a nested `when` in an entry's body does not count.
pub fn dispatch<'tree>(node: Node<'tree>, _: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != WHEN_EXPRESSION {
        return None;
    }
    let parts = named_children(node);
    let has_subject = parts.iter().any(|part| part.kind_name() == "when_subject");
    let entries: Vec<Node> = parts
        .into_iter()
        .filter(|child| child.kind_name() == WHEN_ENTRY)
        .collect();
    let has_fallback = entries.iter().any(|entry| has_token(*entry, ELSE));
    let arms = entries
        .into_iter()
        .map(|entry| {
            let mut cursor = entry.walk();
            let conditions: Vec<Node> = entry
                .children_by_field_name("condition", &mut cursor)
                .collect();
            Arm {
                guarded: !has_subject,
                body: named_children(entry)
                    .into_iter()
                    .filter(|part| !conditions.contains(part))
                    .collect(),
            }
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_fallback,
    })
}
