//! # Dictated
//!
//! What is written the way something else asks, and so is no code written twice: the signature
//! of a function, and the implementation of a contract.

use std::collections::HashSet;

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::LanguageAdapter;
use crate::traversal::child_of_kind;

/// The field a grammar names the body of a definition by.
const BODY: &str = "body";
/// The kinds a grammar without that field gives the body of a definition.
const BODY_KINDS: [&str; 1] = ["function_body"];
/// The kinds of what a callable does before its body: a C++ constructor's list of member
/// initializers, and the call of another constructor in C# and Kotlin.
const WORK_KINDS: [&str; 3] = [
    "field_initializer_list",
    "constructor_initializer",
    "constructor_delegation_call",
];

/// What a walk is inside, as far as it decides whether a node is dictated.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inside {
    /// An implementation of a contract (`LanguageAdapter::implements_contract`).
    Contract,
    /// A callable, outside its body: its signature.
    Signature,
    /// The body of a callable.
    Body,
}

/// Where a walk is with respect to the callables and the implementations of contracts around
/// it.
///
/// invariant: a node is dictated when it lies in a callable outside the callable's body, or is
/// an implementation of a contract or lies in one outside the bodies of its callables, or is a
/// callable declared without a body (`LanguageAdapter::is_signature`) or lies in one. The
/// parameters of a function, their types, and its bounds are dictated; so are an `impl` of a
/// trait, its list of items, and each method in it. A body and what is in it are not, and
/// neither is a callable that no contract asks for, taken whole.
/// invariant: what a callable does before its body (`WORK_KINDS`) is not dictated. A list of
/// member initializers is the work of a constructor as much as its body is, and nothing that
/// calls the constructor asks for it.
/// decision: a default value is dictated with its parameter. It is a part of what the callers
/// are offered, and a row of functions with the same defaults has not written code twice.
/// invariant: a body that is itself a callable, as that of `a => b => …` is, is a body to the
/// callable around it and has a signature of its own, which is dictated like any other.
/// decision: a signature is no piece of its own. Whoever calls the function decides what it
/// takes, a dispatcher or a callback type as much as a trait, so a hundred functions with the
/// same parameters have not written the same code a hundred times. What they do with the
/// parameters is what can be shared, and a body is compared like any other code.
/// decision: what is dictated adds nothing to the size of the pieces around it (`fragments`).
/// A function is as large as its body, and two functions that are alike from the first token
/// to the last are found by their bodies.
#[derive(Default)]
pub(super) struct Dictated {
    /// What the walk is inside, outermost first, each with the `Node::id` it started at.
    inside: Vec<(usize, Inside)>,
    /// The bodies of the callables seen and not yet entered.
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
        let before_body = matches!(self.inside.last(), Some((_, Inside::Signature)))
            && WORK_KINDS.contains(&node.kind_name());
        if self.bodies.remove(&node.id()) || before_body {
            self.inside.push((node.id(), Inside::Body));
        }
        let around = self.inside.last().map(|(_, inside)| *inside);
        let in_form = matches!(around, Some(Inside::Contract | Inside::Signature));
        if (language.implements_contract)(node) {
            self.inside.push((node.id(), Inside::Contract));
            return true;
        }
        if (language.is_signature)(node) {
            // No body is awaited, so all of the node is its signature.
            self.inside.push((node.id(), Inside::Signature));
            return true;
        }
        if self.starts_callable(node, parsed, language) {
            self.inside.push((node.id(), Inside::Signature));
            // A callable is dictated as a whole only where a contract asks for it.
            return in_form;
        }
        in_form
    }

    /// Whether a node starts a callable with a body of its own, whose bodies are then awaited.
    ///
    /// decision: where a language measures a callable as a whole, as F# does a `let` with one
    /// head and Kotlin every function, the body is what the grammar names so: the field `BODY`,
    /// or a child of one of `BODY_KINDS`. Without one the callable has no signature apart from
    /// its work, and nothing in it is dictated.
    fn starts_callable(
        &mut self,
        node: Node,
        parsed: &ParsedSource,
        language: &LanguageAdapter,
    ) -> bool {
        let bodies: Vec<usize> = (language.callable_views)(node, parsed)
            .iter()
            .flat_map(|view| view.bodies())
            .filter_map(|body| {
                if body.id() == node.id() {
                    node.child_by_field_name(BODY)
                        .or_else(|| BODY_KINDS.iter().find_map(|kind| child_of_kind(node, kind)))
                } else {
                    Some(body)
                }
            })
            .map(|body| body.id())
            .collect();
        let starts = !bodies.is_empty();
        self.bodies.extend(bodies);
        starts
    }

    pub(super) fn leave(&mut self, node: Node) {
        // A body that is itself a callable was entered as both.
        while self
            .inside
            .pop_if(|(inside, _)| *inside == node.id())
            .is_some()
        {}
    }
}
