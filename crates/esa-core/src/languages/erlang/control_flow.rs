//! # Erlang control flow
//!
//! What the Erlang adapter knows about control flow: `case`, `if`, and `receive` dispatch over
//! clauses, and each is one branching construct.

use esa_grammars::{Node, ParsedSource};

use super::clauses::ANONYMOUS_FUN;
use crate::languages::{BooleanOperator, CognitiveIncrement, CognitiveStructure};
use crate::traversal::{children, named_children};

pub const CASE_EXPR: &str = "case_expr";
pub const IF_EXPR: &str = "if_expr";
pub const RECEIVE_EXPR: &str = "receive_expr";
pub const CATCH_CLAUSE: &str = "catch_clause";
pub const CR_CLAUSE: &str = "cr_clause";
pub const IF_CLAUSE: &str = "if_clause";
/// The atom of a guard that always holds.
pub const TRUE: &str = "true";
const DISPATCH_CLAUSES: [&str; 2] = [CR_CLAUSE, IF_CLAUSE];

/// Whether a `case` clause matches anything: a bare variable pattern without a guard.
fn is_catch_all_case(clause: &Node) -> bool {
    clause.child_by_field_name("guard").is_none()
        && clause
            .child_by_field_name("pat")
            .is_some_and(|pattern| pattern.kind() == "var")
}

/// Whether an `if` clause always holds: its guard has `true` among its named children.
fn is_unconditional_if(clause: &Node, parsed: &ParsedSource) -> bool {
    clause.child_by_field_name("guard").is_some_and(|guard| {
        named_children(guard)
            .into_iter()
            .any(|item| parsed.text_of(item) == TRUE)
    })
}

/// The outcomes of a dispatch form. A `case` or `if` has one per clause, plus the unmatched path
/// unless a clause catches everything. A `receive` has one per clause, plus its `after`.
pub fn branch_count(node: Node, parsed: &ParsedSource) -> Option<usize> {
    let clauses: Vec<Node> = named_children(node)
        .into_iter()
        .filter(|child| DISPATCH_CLAUSES.contains(&child.kind()))
        .collect();
    let extra = match node.kind() {
        CASE_EXPR => !clauses.iter().any(is_catch_all_case),
        IF_EXPR => !clauses
            .iter()
            .any(|clause| is_unconditional_if(clause, parsed)),
        RECEIVE_EXPR => node.child_by_field_name("after").is_some(),
        _ => return None,
    };
    Some(clauses.len() + usize::from(extra))
}

/// The cognitive role of a node. A dispatch form is one structure whose clauses are a level
/// deeper; it is not a chain of alternatives.
pub fn cognitive_structure<'tree>(
    node: Node<'tree>,
    _parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    use CognitiveStructure::{BooleanGroup, Closure, Flow};
    match node.kind() {
        CASE_EXPR | IF_EXPR | RECEIVE_EXPR => {
            let arms = named_children(node)
                .into_iter()
                .filter(|child| matches!(child.kind(), CR_CLAUSE | IF_CLAUSE | "receive_after"))
                .collect();
            Some(Flow(CognitiveIncrement::Structural, arms))
        }
        CATCH_CLAUSE => node
            .child_by_field_name("body")
            .map(|body| Flow(CognitiveIncrement::Structural, vec![body])),
        ANONYMOUS_FUN => Some(Closure),
        "paren_expr" => node.child_by_field_name("expr").map(BooleanGroup),
        _ => None,
    }
}

/// The short-circuit operator of a binary expression: `andalso` or `orelse`.
pub fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    if node.kind() != "binary_op_expr" {
        return None;
    }
    children(node)
        .into_iter()
        .find_map(|child| match child.kind() {
            "andalso" => Some(BooleanOperator::And),
            "orelse" => Some(BooleanOperator::Or),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use esa_grammars::Grammar;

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

    fn outcomes(parsed: &ParsedSource, kind: &str) -> Option<usize> {
        branch_count(first(parsed, kind), parsed)
    }

    #[test]
    fn a_case_counts_its_clauses_and_the_unmatched_path_unless_a_variable_catches_all() {
        assert_eq!(
            outcomes(&parse("f(X) -> case X of a -> 1; b -> 2 end."), CASE_EXPR),
            Some(3)
        );
        assert_eq!(
            outcomes(&parse("f(X) -> case X of a -> 1; _ -> 2 end."), CASE_EXPR),
            Some(2)
        );
        assert_eq!(
            outcomes(
                &parse("f(X) -> case X of a -> 1; Y when Y > 1 -> 2 end."),
                CASE_EXPR
            ),
            Some(3)
        );
    }

    #[test]
    fn an_if_counts_its_clauses_and_the_unmatched_path_unless_one_is_true() {
        assert_eq!(
            outcomes(&parse("f(X) -> if X > 1 -> a; X < 0 -> b end."), IF_EXPR),
            Some(3)
        );
        assert_eq!(
            outcomes(&parse("f(X) -> if X > 1 -> a; true -> b end."), IF_EXPR),
            Some(2)
        );
    }

    #[test]
    fn a_receive_counts_its_clauses_and_its_after() {
        assert_eq!(
            outcomes(&parse("f() -> receive a -> 1; b -> 2 end."), RECEIVE_EXPR),
            Some(2)
        );
        assert_eq!(
            outcomes(
                &parse("f() -> receive a -> 1 after 10 -> 2 end."),
                RECEIVE_EXPR
            ),
            Some(2)
        );
    }

    #[test]
    fn the_short_circuit_operators_are_boolean_operators_and_the_strict_ones_are_not() {
        let operator = |source: &str| {
            let parsed = parse(source);
            boolean_operator(first(&parsed, "binary_op_expr"), &parsed)
        };

        assert_eq!(
            operator("f(A, B) -> A andalso B."),
            Some(BooleanOperator::And)
        );
        assert_eq!(
            operator("f(A, B) -> A orelse B."),
            Some(BooleanOperator::Or)
        );
        assert_eq!(operator("f(A, B) -> A and B."), None);
    }
}
