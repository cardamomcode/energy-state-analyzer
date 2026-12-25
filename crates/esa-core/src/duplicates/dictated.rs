//! # Dictated
//!
//! What is written the way a contract asks, and so is no code written twice.

use std::collections::HashSet;

use esa_grammars::{Node, ParsedSource};

use crate::languages::LanguageAdapter;

/// Where a walk is with respect to the implementations of contracts
/// (`LanguageAdapter::implements_contract`) around it.
///
/// invariant: a node is dictated when it is an implementation of a contract or lies in one,
/// outside the bodies of the implementation's callables. An `impl` of a trait, its list of
/// items, a method, and the method's signature are dictated; the method's body and what is in
/// it are not.
/// decision: a method's body is still compared. The contract says what the method is called
/// and what it takes, not how it does its work, and that work is what can be shared.
#[derive(Default)]
pub(super) struct Dictated {
    /// The implementations and the bodies the walk is inside, outermost first, each by its
    /// `Node::id` and whether it is a body.
    inside: Vec<(usize, bool)>,
    /// The bodies of the callables seen in an implementation and not yet entered.
    bodies: HashSet<usize>,
}

impl Dictated {
    /// Enter a node, and say whether it is dictated.
    pub(super) fn enter(
        &mut self,
        node: Node,
        parsed: &ParsedSource,
        language: &LanguageAdapter,
    ) -> bool {
        let in_form = self.inside.last().is_some_and(|(_, is_body)| !is_body);
        if in_form && self.bodies.remove(&node.id()) {
            self.inside.push((node.id(), true));
            return false;
        }
        if (language.implements_contract)(node) {
            self.inside.push((node.id(), false));
            return true;
        }
        if in_form {
            let views = (language.callable_views)(node, parsed);
            self.bodies.extend(
                views
                    .iter()
                    .flat_map(|view| view.bodies())
                    .map(|body| body.id()),
            );
        }
        in_form
    }

    pub(super) fn leave(&mut self, node: Node) {
        self.inside.pop_if(|(inside, _)| *inside == node.id());
    }
}
