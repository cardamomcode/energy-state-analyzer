//! # Dispatch syntax
//!
//! What an adapter says about a multi-way decision — a `match`, `switch`, `when`, or Erlang
//! `case` — so that the cyclomatic rule can tell an arm that only names its case and hands over
//! from an arm that does the work itself.

use esa_grammars::{Node, NodeKind};

use crate::traversal::{is_comment, named_children};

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

/// The arms of a decision whose grammar holds them in a node of their own: the nodes of the given
/// kinds two levels below it, in source order.
pub fn held_arms<'tree>(node: Node<'tree>, arm_kinds: &[&str]) -> Vec<Node<'tree>> {
    named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| arm_kinds.contains(&child.kind_name()))
        .collect()
}

/// The node kinds of a `match` whose arms name their `guard`: Python's and F#'s.
pub struct MatchSyntax {
    /// The node that forms the decision.
    pub match_kind: &'static str,
    /// The node that forms one arm.
    pub arm: &'static str,
    /// The field of an arm that holds its body.
    pub body: &'static str,
}

impl MatchSyntax {
    /// The arms of a `match`, or `None` for any other node. An arm is guarded when it has a guard,
    /// and an input can match none unless `is_fallback` holds for an arm.
    pub fn dispatch<'tree>(
        &self,
        node: Node<'tree>,
        is_fallback: impl Fn(Node<'tree>) -> bool,
    ) -> Option<Dispatch<'tree>> {
        if node.kind_name() != self.match_kind {
            return None;
        }
        let arms = held_arms(node, &[self.arm]);
        let has_unmatched_path = !arms.iter().any(|arm| is_fallback(*arm));
        let arms = arms
            .into_iter()
            .map(|arm| Arm {
                guarded: arm.child_by_field_name("guard").is_some(),
                body: arm.child_by_field_name(self.body).into_iter().collect(),
            })
            .collect();
        Some(Dispatch {
            arms,
            has_unmatched_path,
        })
    }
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
    /// Kinds that hold one step and then everything after it, each inside the one before: a
    /// `let` with its continuation and a sequence, in a grammar without statement blocks.
    ///
    /// invariant: each such node is one more step than what follows it.
    pub chains: &'static [&'static str],
}

impl ArmSyntax {
    /// The steps of a body: its nodes without comments, without what only ends an arm, and
    /// with a wrapper around one thing read as that thing.
    ///
    /// invariant: `X => f(a)` and `X => { f(a) }` have the same steps, so a formatter that adds
    /// or removes the braces does not change what the body counts as.
    pub fn unwrapped<'tree>(&self, body: Vec<Node<'tree>>) -> Vec<Node<'tree>> {
        let mut steps = body;
        loop {
            steps
                .retain(|step| !is_comment(*step) && !self.terminators.contains(&step.kind_name()));
            match steps[..] {
                [only] if self.wrappers.contains(&only.kind_name()) => steps = named_children(only),
                _ => return steps,
            }
        }
    }
}
