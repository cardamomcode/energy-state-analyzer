//! # Callable view
//!
//! One independently analyzable callable as an adapter reports it, and what a detector may do with
//! the several clauses a grammar writes one function as.

use esa_grammars::Node;

use super::structure::CallableRole;

/// One independently analyzable callable: a named function or an anonymous one.
///
/// invariant: `anchor` is where a finding about the callable is reported, and `body` is the syntax
/// measured. They are the same node when the grammar gives the callable no separate body.
/// invariant: `parameters` holds the explicit parameters in source order, one node each. What the
/// grammar treats as a receiver, a capture, or an implicit value is the adapter's decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallableView<'tree> {
    pub anchor: Node<'tree>,
    pub body: Node<'tree>,
    /// The node under which the callable's return type annotation is found.
    pub return_type_root: Node<'tree>,
    pub role: CallableRole,
    /// The name the callable is defined or bound under, when it has one.
    pub binding_name: Option<String>,
    pub parameters: Vec<Node<'tree>>,
    /// Whether this is a further clause of the function the callable before it began: the
    /// grammar writes one function as several definitions, and they are measured as one.
    pub continues: bool,
    /// The bodies of the clauses that continue this callable, once they are merged into it.
    pub more_bodies: Vec<Node<'tree>>,
}

impl<'tree> CallableView<'tree> {
    /// The syntax measured for this callable: its body, then those of the clauses merged into it.
    pub fn bodies(&self) -> impl Iterator<Item = Node<'tree>> + '_ {
        std::iter::once(self.body).chain(self.more_bodies.iter().copied())
    }

    /// Merge a further clause of this function into it. The finding stays at the first clause.
    pub fn absorb(&mut self, clause: CallableView<'tree>) {
        self.more_bodies.push(clause.body);
        self.more_bodies.extend(clause.more_bodies);
    }
}
