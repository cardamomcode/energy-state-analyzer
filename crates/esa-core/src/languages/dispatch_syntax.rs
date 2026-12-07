//! # Dispatch syntax
//!
//! What an adapter says about a multi-way decision — a `match`, `switch`, `when`, or Erlang
//! `case` — so that the cyclomatic rule can tell an arm that only names its case and hands over
//! from an arm that does the work itself.

use esa_grammars::Node;

/// One arm of a dispatch.
pub struct Arm<'tree> {
    /// Whether more than the pattern selects the arm: it has a guard, or its "pattern" is a
    /// condition, as in a Kotlin `when` without a subject and an Erlang `if`.
    pub guarded: bool,
    /// The nodes of the arm's body in source order: one expression, or its statements.
    pub body: Vec<Node<'tree>>,
}

/// A multi-way decision: its arms, and whether some input matches none of them.
pub struct Dispatch<'tree> {
    pub arms: Vec<Arm<'tree>>,
    /// Whether an input can pass every arm. False when the language requires the arms to be
    /// exhaustive or one arm catches everything.
    pub has_unmatched_path: bool,
}

/// What a grammar calls the parts of an arm's body that decide whether the arm is one step.
pub struct ArmSyntax {
    /// Kinds that only hold what is inside them: a block, braces, parentheses, an expression
    /// used as a statement.
    ///
    /// invariant: a formatter may add or remove these around one expression, so a wrapper with
    /// one thing inside is read as that thing.
    pub wrappers: &'static [&'static str],
    /// Kinds that only end the arm, such as `break`, and are no step of their own.
    pub terminators: &'static [&'static str],
    /// Kinds that are more than one step whatever they hold: a local binding followed by its
    /// use, and a sequence of expressions.
    pub steps: &'static [&'static str],
}
