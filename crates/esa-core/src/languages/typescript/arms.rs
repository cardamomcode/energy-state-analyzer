//! # TypeScript arms
//!
//! What the adapter says about the arms of a multi-way decision: its `switch` cases, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{SWITCH_CASE, SWITCH_DEFAULT, SWITCH_STATEMENT};
use crate::languages::{Arm, ArmSyntax, Dispatch};
use crate::traversal::named_children;

/// What makes the body of a `case` one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &[
        "statement_block",
        "parenthesized_expression",
        "expression_statement",
    ],
    terminators: &["break_statement"],
    steps: &["lexical_declaration", "variable_declaration"],
    chains: &[],
};

/// The cases of a `switch`, with its `default`: the body of a case is its statements. No case
/// is guarded. An input can match none unless there is a `default`.
pub fn dispatch<'tree>(node: Node<'tree>, _parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != SWITCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| matches!(child.kind_name(), SWITCH_CASE | SWITCH_DEFAULT))
        .collect();
    let has_default = cases.iter().any(|case| case.kind_name() == SWITCH_DEFAULT);
    let arms = cases
        .into_iter()
        .map(|case| {
            let mut cursor = case.walk();
            Arm {
                guarded: false,
                body: case.children_by_field_name("body", &mut cursor).collect(),
            }
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_default,
    })
}
