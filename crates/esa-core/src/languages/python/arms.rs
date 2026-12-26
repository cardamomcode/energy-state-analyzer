//! # Python arms
//!
//! What the adapter says about the arms of a multi-way decision: its `match` clauses, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{CASE_CLAUSE, MATCH_STATEMENT, is_fallback_case};
use crate::languages::{Arm, ArmSyntax, Dispatch};
use crate::traversal::named_children;

/// What makes the body of a `case` one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["block", "parenthesized_expression", "expression_statement"],
    terminators: &[],
    steps: &[],
    chains: &[],
};

/// The clauses of a `match`: a clause is guarded when it has an `if`, and its body is its
/// block. An input can match none unless a fallback clause catches it.
///
/// invariant: the fallback is read from each clause's pattern, so a `case _` in a string, a
/// comment, or a nested `match` in a clause's body does not count.
pub fn dispatch<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != MATCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind_name() == CASE_CLAUSE)
        .collect();
    let has_fallback = cases.iter().any(|case| is_fallback_case(*case, parsed));
    let arms = cases
        .into_iter()
        .map(|case| Arm {
            guarded: case.child_by_field_name("guard").is_some(),
            body: case
                .child_by_field_name("consequence")
                .into_iter()
                .collect(),
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_fallback,
    })
}
