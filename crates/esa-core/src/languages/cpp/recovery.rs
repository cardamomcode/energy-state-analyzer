//! # C++ recovery
//!
//! What the C++ adapter knows about error boundaries: the parts of a `try` statement, and
//! which statements make up a function's body.

use esa_grammars::Node;

use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::named_children;

const COMPOUND_STATEMENT: &str = "compound_statement";
const TRY_STATEMENT: &str = "try_statement";
/// The language has no `finally`; handlers are the only recovery work.
const RECOVERY_CLAUSES: [&str; 1] = ["catch_clause"];

/// The statements of a node's body: the named children of its compound statement, or of the node
/// itself when it has no block. Comments are among them.
pub fn body_items(node: Node) -> Vec<Node> {
    let parts = named_children(node);
    match parts.iter().find(|part| part.kind() == COMPOUND_STATEMENT) {
        Some(block) => named_children(*block),
        None => parts,
    }
}

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind() != TRY_STATEMENT {
        return None;
    }
    let parts = named_children(node);
    let protected = named_children(
        *parts
            .iter()
            .find(|part| part.kind() == COMPOUND_STATEMENT)?,
    );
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
