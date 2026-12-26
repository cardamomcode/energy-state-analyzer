//! # C# arms
//!
//! What the adapter says about the arms of a multi-way decision: its `switch` sections, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{DEFAULT, SWITCH_SECTION, SWITCH_STATEMENT};
use crate::languages::{Arm, ArmSyntax, Dispatch};
use crate::traversal::{children, has_token, named_children};

/// What makes the body of a `switch` section one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["block", "parenthesized_expression", "expression_statement"],
    terminators: &["break_statement"],
    steps: &["local_declaration_statement"],
    chains: &[],
};

/// The statements of a section: its named children after the colon that ends its label.
fn section_statements(section: Node) -> Vec<Node> {
    children(section)
        .into_iter()
        .skip_while(|child| child.is_named() || child.kind_name() != ":")
        .filter(|child| child.is_named())
        .collect()
}

/// The sections of a `switch` statement: a section is guarded when its label has a `when`. An
/// input can match none unless a section has the `default` label.
///
/// invariant: the grammar gives every label a section of its own, so `case 1: case 2:` are two,
/// and the first has no statements.
pub fn dispatch<'tree>(node: Node<'tree>, _: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != SWITCH_STATEMENT {
        return None;
    }
    let sections: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind_name() == SWITCH_SECTION)
        .collect();
    let has_fallback = sections.iter().any(|section| has_token(*section, DEFAULT));
    let arms = sections
        .into_iter()
        .map(|section| Arm {
            guarded: named_children(section)
                .iter()
                .any(|part| part.kind_name() == "when_clause"),
            body: section_statements(section),
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: !has_fallback,
    })
}
