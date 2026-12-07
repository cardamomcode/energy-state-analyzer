//! # Kotlin recovery
//!
//! What the Kotlin adapter knows about error boundaries: the parts of a `try` expression, and
//! which statements make up a function's body.

use esa_grammars::Node;

use crate::languages::ErrorHandlingRegion;
use crate::languages::recovery_syntax::RecoverySyntax;

pub const FUNCTION_BODY: &str = "function_body";

const SYNTAX: RecoverySyntax = RecoverySyntax {
    try_kind: "try_expression",
    block: "block",
    block_wrappers: &[FUNCTION_BODY],
    recovery_clauses: &["catch_block", "finally_block"],
};

/// The statements of a node's body, comments left out.
pub fn body_items(node: Node) -> Vec<Node> {
    SYNTAX.body_items(node)
}

/// The error boundary a `try` expression forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}
