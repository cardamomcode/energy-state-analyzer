//! # Kotlin recovery
//!
//! What the Kotlin adapter knows about error boundaries: the parts of a `try` expression.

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

/// The error boundary a `try` expression forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}

#[cfg(all(test, feature = "kotlin"))]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::languages::test_support::{boundary_shape, first};

    fn shape(source: &str) -> Option<(usize, Vec<(usize, bool)>)> {
        let parsed = ParsedSource::parse(Grammar::Kotlin, source).unwrap();
        boundary_shape(error_handling_region(first(&parsed, "try_expression")))
    }

    #[test]
    fn a_try_protects_its_block_and_each_clause_is_a_recovery_body() {
        assert_eq!(
            shape("fun f() { try { a(); b() } catch (e: E) { c() } finally { d() } }"),
            Some((2, vec![(1, false), (1, true)]))
        );
    }

    #[test]
    fn a_comment_is_not_a_statement_of_a_body() {
        assert_eq!(
            shape("fun f() { try { a() } catch (e: E) { /* ignored */ } }"),
            Some((1, vec![(0, false)]))
        );
    }
}
