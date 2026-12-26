//! # C++ arms
//!
//! What the adapter says about the arms of a multi-way decision: its `switch` cases, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::SWITCH_STATEMENT;
use crate::languages::{Arm, ArmSyntax, Dispatch};
use crate::traversal::{children, named_children};

/// What makes the body of a `case` one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &[
        "compound_statement",
        "parenthesized_expression",
        "expression_statement",
    ],
    terminators: &["break_statement"],
    steps: &["declaration"],
    chains: &[],
};

/// The cases of a `switch`: the body of a case is what follows its value. No case is guarded.
/// An input can match none unless one case is the default.
pub fn dispatch<'tree>(node: Node<'tree>, _parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != SWITCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind_name() == "case_statement")
        .collect();
    let has_default = cases.iter().any(|case| {
        children(*case)
            .into_iter()
            .any(|child| child.kind_name() == "default")
    });
    let arms = cases
        .into_iter()
        .map(|case| {
            let value = case.child_by_field_name("value");
            Arm {
                guarded: false,
                body: named_children(case)
                    .into_iter()
                    .filter(|part| Some(*part) != value)
                    .collect(),
            }
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_default,
    })
}
