//! # Python recovery
//!
//! What the Python adapter knows about error boundaries: the parts of a `try` statement.

use esa_grammars::Node;

use crate::languages::ErrorHandlingRegion;
use crate::languages::recovery_syntax::RecoverySyntax;

const SYNTAX: RecoverySyntax = RecoverySyntax {
    try_kind: "try_statement",
    block: "block",
    block_wrappers: &[],
    // A `try` statement's `else` clause is neither recovery nor cleanup: it runs only when nothing
    // failed. An `except*` handler is a clause kind of its own in the grammar.
    recovery_clauses: &["except_clause", "except_group_clause", "finally_clause"],
};

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}

#[cfg(all(test, feature = "python"))]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::languages::test_support::{boundary_shape, first};

    fn shape(source: &str) -> Option<(usize, Vec<(usize, bool)>)> {
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        boundary_shape(error_handling_region(first(&parsed, "try_statement")))
    }

    #[test]
    fn a_try_protects_its_block_and_each_clause_is_a_recovery_body() {
        assert_eq!(
            shape("try:\n    a()\n    b()\nexcept E:\n    c()\nfinally:\n    d()\n"),
            Some((2, vec![(1, false), (1, true)]))
        );
    }

    #[test]
    fn a_comment_is_not_a_statement_of_a_body() {
        assert_eq!(
            shape("try:\n    a()\nexcept E:\n    # only a comment\n    pass\n"),
            Some((1, vec![(1, false)]))
        );
    }
}
