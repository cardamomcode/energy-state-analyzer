//! # Erlang recovery
//!
//! What the Erlang adapter knows about error boundaries: the parts of a `try` expression.

use esa_grammars::Node;

use super::clauses::body_items;
use super::control_flow::{CATCH_CLAUSE, CR_CLAUSE};
use crate::languages::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::{named_children, without_comments};

pub const TRY_EXPR: &str = "try_expr";
const TRY_AFTER: &str = "try_after";
/// The parts of a `try` that are not protected work.
///
/// invariant: a `try … of` is turned away before these are asked about, so its clauses are not
/// among them.
const TRY_CONTINUATIONS: [&str; 2] = [CATCH_CLAUSE, TRY_AFTER];

/// The error boundary a `try … catch` or `try … after` forms.
///
/// decision: a `try … of` forms none. Its success clauses are a continuation that the shares
/// the error-boundary rules compute do not represent.
/// invariant: the protected items are the named children before the first clause, comments left
/// out.
pub fn error_handling_region(node: Node) -> Option<ErrorHandlingRegion> {
    if node.kind() != TRY_EXPR {
        return None;
    }
    let parts = named_children(node);
    if parts.iter().any(|part| part.kind() == CR_CLAUSE) {
        return None;
    }
    let of_kind = |kind: &'static str| parts.iter().filter(move |part| part.kind() == kind);
    let recovery_bodies: Vec<RecoveryBody> = of_kind(CATCH_CLAUSE)
        .chain(of_kind(TRY_AFTER))
        .map(|clause| RecoveryBody {
            anchor: *clause,
            items: body_items(*clause),
        })
        .collect();
    if recovery_bodies.is_empty() {
        return None;
    }
    let protected = without_comments(
        parts
            .iter()
            .take_while(|part| !TRY_CONTINUATIONS.contains(&part.kind()))
            .copied()
            .collect(),
    );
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

#[cfg(test)]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Erlang, source).unwrap()
    }

    /// The first named node of the kind `kind`, in source order.
    fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && node.kind() == kind
                && node.is_named()
            {
                return node;
            }
        }
        panic!("no {kind} in the source");
    }

    /// How many protected items and how many items per recovery body a `try` has.
    fn region(source: &str) -> Option<(usize, Vec<usize>)> {
        let parsed = parse(source);
        error_handling_region(first(&parsed, TRY_EXPR)).map(|region| {
            let bodies = region
                .recovery_bodies
                .iter()
                .map(|body| body.items.len())
                .collect();
            (region.protected_items.len(), bodies)
        })
    }

    #[test]
    fn a_try_protects_what_stands_before_its_catch_and_after_clauses() {
        assert_eq!(
            region("f() -> try a(), b() catch _:_ -> c(), d(), e() after g() end."),
            Some((2, vec![3, 1]))
        );
    }

    #[test]
    fn a_try_of_forms_no_error_boundary() {
        assert_eq!(
            region("f() -> try a() of ok -> 1 catch _:_ -> 2 end."),
            None
        );
    }
}
