//! # Python recovery
//!
//! What the Python adapter knows about error boundaries: the parts of a `try` statement, and
//! which statements make up a function's body.

use esa_grammars::Node;

use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::named_children;

const BLOCK: &str = "block";
const TRY_STATEMENT: &str = "try_statement";
/// The clauses whose bodies are recovery or cleanup work. A `try` statement's `else` clause is
/// neither: it runs only when nothing failed.
/// An `except*` handler is a clause kind of its own in the grammar.
const RECOVERY_CLAUSES: [&str; 3] = ["except_clause", "except_group_clause", "finally_clause"];
const COMMENT: &str = "comment";

/// The statements among a node's named children.
///
/// decision: a comment is not a statement. Counting it made the error-boundary shares, and so the
/// findings, depend on how much a body is commented.
fn statements(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| child.kind() != COMMENT)
        .collect()
}

/// The statements of a node's body: those of its block, or of the node itself when it has no
/// block.
pub fn body_items(node: Node) -> Vec<Node> {
    match named_children(node)
        .into_iter()
        .find(|part| part.kind() == BLOCK)
    {
        Some(block) => statements(block),
        None => statements(node),
    }
}

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind() != TRY_STATEMENT {
        return None;
    }
    let parts = named_children(node);
    let protected = statements(*parts.iter().find(|part| part.kind() == BLOCK)?);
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
