//! # C++ recovery
//!
//! What the C++ adapter knows about error boundaries: the parts of a `try` statement, and
//! which statements make up a function's body.

use esa_grammars::Node;

use crate::languages::ErrorHandlingRegion;
use crate::languages::recovery_syntax::RecoverySyntax;

const SYNTAX: RecoverySyntax = RecoverySyntax {
    try_kind: "try_statement",
    block: "compound_statement",
    block_wrappers: &[],
    // The language has no `finally`; handlers are the only recovery work.
    recovery_clauses: &["catch_clause"],
};

/// The statements of a node's body, comments left out.
pub fn body_items(node: Node) -> Vec<Node> {
    SYNTAX.body_items(node)
}

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}
