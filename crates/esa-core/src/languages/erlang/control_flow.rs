//! # Erlang control flow
//!
//! What the Erlang adapter knows about control flow: `case`, `if`, and `receive` dispatch over
//! clauses, and each is one branching construct.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::clauses::ANONYMOUS_FUN;
use crate::languages::cognitive_syntax::BooleanSyntax;

use crate::languages::{
    Arm, ArmSyntax, BooleanOperator, CognitiveIncrement, CognitiveStructure, Dispatch,
};
use crate::traversal::named_children;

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
            .is_some_and(|pattern| pattern.kind_name() == "var")
}

/// Whether a guard always holds: one of its alternatives, written apart by `;`, is `true` alone.
/// `true, X > 1` does not always hold; `true; X > 1` does.
pub fn is_always_true(guard: Node, parsed: &ParsedSource) -> bool {
    named_children(guard)
        .into_iter()
        .any(|alternative| parsed.text_of(alternative) == TRUE)
}

/// Whether an `if` clause always holds.
fn is_unconditional_if(clause: &Node, parsed: &ParsedSource) -> bool {
    clause
        .child_by_field_name("guard")
        .is_some_and(|guard| is_always_true(guard, parsed))
}

/// What makes the body of a clause one step or several. A clause body lists its expressions,
/// so several steps are several nodes and no kind needs naming.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["paren_expr", "block_expr"],
    terminators: &[],
    steps: &[],
    chains: &[],
};

/// The expressions of a clause's body.
fn clause_expressions(clause: Node) -> Vec<Node> {
    clause
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default()
}

/// The clauses of a dispatch form. In a `case` or `if` an input can match none unless a clause
/// catches everything. A `receive` has its `after` as one more arm.
///
/// decision: every clause of an `if` is guarded: it has no pattern, only a condition.
/// decision: the `after` of a `receive` is an arm that is never flat. It is what happens when
/// no message arrives in time, which no clause's pattern selects.
pub fn dispatch<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    let clauses: Vec<Node> = named_children(node)
        .into_iter()
        .filter(|child| DISPATCH_CLAUSES.contains(&child.kind_name()))
        .collect();
    let has_unmatched_path = match node.kind_name() {
        CASE_EXPR => !clauses.iter().any(is_catch_all_case),
        IF_EXPR => !clauses
            .iter()
            .any(|clause| is_unconditional_if(clause, parsed)),
        RECEIVE_EXPR => false,
        _ => return None,
    };
    let timeout = node.child_by_field_name("after").map(|_| Arm {
        guarded: true,
        body: Vec::new(),
    });
    let arms = clauses
        .into_iter()
        .map(|clause| Arm {
            guarded: clause.kind_name() == IF_CLAUSE
                || clause.child_by_field_name("guard").is_some(),
            body: clause_expressions(clause),
        })
        .chain(timeout)
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path,
    })
}

/// The cognitive role of a node. A dispatch form is one structure whose clauses are a level
/// deeper; it is not a chain of alternatives.
pub fn cognitive_structure<'tree>(
    node: Node<'tree>,
    _parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    use CognitiveStructure::{BooleanGroup, Closure, Flow};
    match node.kind_name() {
        CASE_EXPR | IF_EXPR | RECEIVE_EXPR => {
            let arms = named_children(node)
                .into_iter()
                .filter(|child| {
                    matches!(child.kind_name(), CR_CLAUSE | IF_CLAUSE | "receive_after")
                })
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

/// The short-circuit operators of a binary expression: `andalso` and `orelse`.
const BOOLEANS: BooleanSyntax = BooleanSyntax {
    expression: "binary_op_expr",
    and: &["andalso"],
    or: &["orelse"],
};

pub fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    BOOLEANS.operator_of(node)
}

#[cfg(all(test, feature = "erlang"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Erlang, source).unwrap()
    }

    /// The first dispatch in the source, as whether each arm is guarded with the number of
    /// expressions in its body, and whether an input can match none.
    fn arms(source: &str) -> (Vec<(bool, usize)>, bool) {
        let parsed = parse(source);
        let found = walk(parsed.tree().root_node())
            .find_map(|step| match step {
                Step::Enter(node) => dispatch(node, &parsed),
                Step::Leave(_) => None,
            })
            .expect("a dispatch in the source");
        (
            found
                .arms
                .iter()
                .map(|arm| (arm.guarded, arm.body.len()))
                .collect(),
            found.has_unmatched_path,
        )
    }

    #[test]
    fn a_case_has_its_clauses_and_an_unmatched_path_unless_a_variable_catches_all() {
        assert_eq!(
            arms("f(X) -> case X of a -> 1; b -> g(), 2 end."),
            (vec![(false, 1), (false, 2)], true)
        );
        assert_eq!(
            arms("f(X) -> case X of a -> 1; _ -> 2 end."),
            (vec![(false, 1), (false, 1)], false)
        );
        assert_eq!(
            arms("f(X) -> case X of a -> 1; Y when Y > 1 -> 2 end."),
            (vec![(false, 1), (true, 1)], true)
        );
    }

    #[test]
    fn every_clause_of_an_if_is_guarded_and_true_catches_all() {
        assert_eq!(
            arms("f(X) -> if X > 1 -> a; X < 0 -> b end."),
            (vec![(true, 1), (true, 1)], true)
        );
        assert_eq!(
            arms("f(X) -> if X > 1 -> a; true -> b end."),
            (vec![(true, 1), (true, 1)], false)
        );
    }

    #[test]
    fn a_receive_has_its_clauses_and_its_after_as_one_more_guarded_arm() {
        assert_eq!(
            arms("f() -> receive a -> 1; b -> 2 end."),
            (vec![(false, 1), (false, 1)], false)
        );
        assert_eq!(
            arms("f() -> receive a -> 1 after 10 -> 2 end."),
            (vec![(false, 1), (true, 0)], false)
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

    #[test]
    fn an_if_clause_always_holds_when_one_alternative_of_its_guard_is_true_alone() {
        let unmatched =
            |guard: &str| arms(&format!("f(X) -> if X > 1 -> 1; {guard} -> 2 end.\n")).1;

        assert!(!unmatched("true"));
        assert!(!unmatched("true; X < 0"));
        assert!(unmatched("true, X < 0"));
    }
}
