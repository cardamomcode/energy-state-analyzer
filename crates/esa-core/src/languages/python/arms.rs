//! # Python arms
//!
//! What the adapter says about the arms of a multi-way decision: its `match` clauses, which of them
//! are guarded, and what each one's body is.

use esa_grammars::{Node, ParsedSource};

use super::{CASE_CLAUSE, MATCH_STATEMENT, is_fallback_case};
use crate::languages::dispatch_syntax::MatchSyntax;
use crate::languages::{ArmSyntax, Dispatch};

/// What makes the body of a `case` one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["block", "parenthesized_expression", "expression_statement"],
    terminators: &[],
    steps: &[],
    chains: &[],
};

/// The parts of a `match`.
const MATCH_SYNTAX: MatchSyntax = MatchSyntax {
    match_kind: MATCH_STATEMENT,
    arm: CASE_CLAUSE,
    body: "consequence",
};

/// The clauses of a `match`: a clause is guarded when it has an `if`, and its body is its
/// block. An input can match none unless a fallback clause catches it.
///
/// invariant: the fallback is read from each clause's pattern, so a `case _` in a string, a
/// comment, or a nested `match` in a clause's body does not count.
pub fn dispatch<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    MATCH_SYNTAX.dispatch(node, |case| is_fallback_case(case, parsed))
}
