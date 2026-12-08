//! # Call syntax
//!
//! Where an argument sits in a call, for the grammars that put the arguments of a call in one
//! list node directly under it.

use esa_grammars::Node;

/// The kinds of an argument list and of the call that holds it.
pub struct ArgumentList {
    pub list: &'static str,
    pub call: &'static str,
}

impl ArgumentList {
    /// Whether a node is an element of this argument list of this kind of call.
    ///
    /// invariant: an argument that a grammar wraps in a node of its own (a keyword argument, an
    /// object-literal field) is not a direct element, so what it labels is not asked about.
    pub fn holds(&self, node: Node) -> bool {
        node.parent().is_some_and(|list| {
            list.kind() == self.list && list.parent().is_some_and(|call| call.kind() == self.call)
        })
    }

    /// Whether a node, already known to be an argument, is the only one of its list.
    pub fn is_sole(&self, node: Node) -> bool {
        node.parent()
            .is_some_and(|list| list.named_child_count() == 1)
    }
}
