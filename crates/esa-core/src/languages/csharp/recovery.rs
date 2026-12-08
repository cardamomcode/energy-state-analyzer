//! # C# recovery
//!
//! What the C# adapter knows about error boundaries: the parts of a `try` statement.

use esa_grammars::Node;

use crate::languages::ErrorHandlingRegion;
use crate::languages::recovery_syntax::RecoverySyntax;

const SYNTAX: RecoverySyntax = RecoverySyntax {
    try_kind: "try_statement",
    block: "block",
    block_wrappers: &[],
    recovery_clauses: &["catch_clause", "finally_clause"],
};

/// The error boundary a `try` statement forms, or `None` for any other node and for a `try`
/// without a protected block.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    SYNTAX.error_handling_region(node)
}

#[cfg(all(test, feature = "csharp"))]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::languages::test_support::{boundary_shape, first};

    fn shape(source: &str) -> Option<(usize, Vec<(usize, bool)>)> {
        let parsed = ParsedSource::parse(Grammar::CSharp, source).unwrap();
        boundary_shape(error_handling_region(first(&parsed, "try_statement")))
    }

    #[test]
    fn a_try_protects_its_block_and_each_clause_is_a_recovery_body() {
        assert_eq!(
            shape(
                "class C { void M() { try { a(); b(); } catch (E e) { c(); } finally { d(); } } }"
            ),
            Some((2, vec![(1, false), (1, true)]))
        );
    }

    #[test]
    fn a_comment_is_not_a_statement_of_a_body() {
        assert_eq!(
            shape("class C { void M() { try { a(); } catch (E e) { /* ignored */ } } }"),
            Some((1, vec![(0, false)]))
        );
    }
}
