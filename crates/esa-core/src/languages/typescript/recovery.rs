//! # TypeScript recovery
//!
//! What the TypeScript adapter knows about error boundaries: the parts of a `try` statement.

use esa_grammars::Node;

use crate::languages::ErrorHandlingRegion;
use crate::languages::recovery_syntax::RecoverySyntax;

const SYNTAX: RecoverySyntax = RecoverySyntax {
    try_kind: "try_statement",
    block: "statement_block",
    block_wrappers: &[],
    recovery_clauses: &["catch_clause", "finally_clause"],
};

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}
