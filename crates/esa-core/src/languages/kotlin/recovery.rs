//! # Kotlin recovery
//!
//! What the Kotlin adapter knows about error boundaries: the parts of a `try` expression, and
//! which statements make up a function's body.

use esa_grammars::Node;

use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::named_children;

const BLOCK: &str = "block";
pub const FUNCTION_BODY: &str = "function_body";
const TRY_EXPRESSION: &str = "try_expression";
const RECOVERY_CLAUSES: [&str; 2] = ["catch_block", "finally_block"];

/// The statements of a node's body: the named children of its block. A function body wrapper is
/// looked through, and a node with neither yields its own named children. Comments are among them.
pub fn body_items(node: Node) -> Vec<Node> {
    let mut owner = node;
    loop {
        let parts = named_children(owner);
        if let Some(block) = parts.iter().find(|part| part.kind() == BLOCK) {
            return named_children(*block);
        }
        match parts.iter().find(|part| part.kind() == FUNCTION_BODY) {
            Some(body) => owner = *body,
            None => return parts,
        }
    }
}

/// The error boundary a `try` expression forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind() != TRY_EXPRESSION {
        return None;
    }
    let parts = named_children(node);
    let protected = named_children(*parts.iter().find(|part| part.kind() == BLOCK)?);
    let recovery_bodies: Vec<RecoveryBody> = parts
        .into_iter()
        .filter(|part| RECOVERY_CLAUSES.contains(&part.kind()))
        .map(|clause| RecoveryBody {
            anchor: clause,
            items: body_items(clause),
        })
        .collect();
    Some(ErrorHandlingRegion {
        anchor: node,
        protected_body: protected.clone(),
        protected_items: protected,
        recovery_items: recovery_bodies
            .iter()
            .flat_map(|body| body.items.clone())
            .collect(),
        recovery_bodies,
    })
}
