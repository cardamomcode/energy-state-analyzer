//! # Kinds
//!
//! The name of a node's kind, read from a table that is built once.
//!
//! The runtime's own `Node::kind` measures and validates the name's bytes on every call. The
//! detectors ask for a kind millions of times in a scan, and that was a tenth of its time.

use std::cell::RefCell;
use std::sync::OnceLock;

use tree_sitter::{Language, Node};

use crate::grammar::Grammar;

/// The kind names of a grammar, each at the index of its kind's number.
///
/// decision: each name is copied once and never freed, because the runtime lends a name only
/// for as long as the caller holds the language, and a node's kind must outlive that.
fn names_of(grammar: Grammar, language: &Language) -> &'static [&'static str] {
    static NAMES: [OnceLock<Vec<&'static str>>; Grammar::ALL.len()] =
        [const { OnceLock::new() }; Grammar::ALL.len()];
    NAMES[grammar as usize].get_or_init(|| {
        (0..language.node_kind_count())
            .map(|id| {
                let name = u16::try_from(id)
                    .ok()
                    .and_then(|id| language.node_kind_for_id(id))
                    .unwrap_or_default();
                &*name.to_owned().leak()
            })
            .collect()
    })
}

/// The kind names of one grammar, with the language they belong to.
struct KindNames {
    language: Language,
    names: &'static [&'static str],
}

thread_local! {
    /// The names this thread read from last.
    ///
    /// decision: remembered because a thread asks about the nodes of one tree, and so of one
    /// grammar, millions of times in a row; looking the grammar up among all of them each time
    /// cost more than reading the name.
    /// decision: per thread and not shared, because a language may not be shared between
    /// threads in a WebAssembly build.
    static LAST_USED: RefCell<Option<KindNames>> = const { RefCell::new(None) };
}

impl KindNames {
    /// The names of a node's grammar, or `None` for a grammar outside this build.
    fn of_grammar_of(node: &Node) -> Option<KindNames> {
        let language = node.language();
        Grammar::ALL.into_iter().find_map(|grammar| {
            let compiled = grammar
                .compiled()
                .filter(|compiled| *compiled == *language)?;
            Some(KindNames {
                names: names_of(grammar, &compiled),
                language: compiled,
            })
        })
    }

    /// The name of a node's kind, or `None` for a node of another grammar and for an error
    /// node, whose number is past the grammar's kinds.
    fn name_of(&self, node: &Node) -> Option<&'static str> {
        (self.language == *node.language())
            .then(|| self.names.get(usize::from(node.kind_id())).copied())
            .flatten()
    }

    /// The name of a node's kind from the names this thread read from last, or from those of
    /// the node's grammar, which are then remembered.
    fn remembered_name_of(node: &Node) -> Option<&'static str> {
        LAST_USED.with_borrow_mut(|last_used| {
            let known = last_used.as_ref().and_then(|names| names.name_of(node));
            known.or_else(|| {
                *last_used = KindNames::of_grammar_of(node);
                last_used.as_ref().and_then(|names| names.name_of(node))
            })
        })
    }
}

/// The name of a node's kind.
pub trait NodeKind<'tree> {
    /// The name of the node's kind, as the grammar spells it: `function_definition`, `if`, `(`.
    ///
    /// invariant: the same text as the runtime's `Node::kind` for every node, an error node and
    /// a node of a grammar outside this build included; those two are asked of the runtime.
    /// decision: detectors call this and never `Node::kind`, which `clippy.toml` refuses.
    fn kind_name(&self) -> &'tree str;
}

impl<'tree> NodeKind<'tree> for Node<'tree> {
    fn kind_name(&self) -> &'tree str {
        match KindNames::remembered_name_of(self) {
            Some(name) => name,
            #[allow(clippy::disallowed_methods)]
            None => self.kind(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::ParsedSource;

    /// Every node of a tree, the root first.
    fn nodes<'tree>(root: Node<'tree>) -> Vec<Node<'tree>> {
        let mut found = vec![root];
        let mut next = 0;
        while let Some(node) = found.get(next).copied() {
            let mut cursor = node.walk();
            found.extend(node.children(&mut cursor));
            next += 1;
        }
        found
    }

    /// A text that is no program in any of the languages, so its tree holds error nodes.
    const BROKEN: &str = "def f(:\n  fn g( { let x = [1, ;\n  class }} -> \"a\" 1.5 if else\n";

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn the_name_is_the_runtimes_for_every_node_also_in_a_tree_with_errors() {
        for grammar in Grammar::ALL {
            let Ok(parsed) = ParsedSource::parse(grammar, BROKEN) else {
                continue;
            };
            let all = nodes(parsed.tree().root_node());
            assert!(all.iter().any(Node::is_error), "{grammar:?} has no error");
            for node in all {
                assert_eq!(node.kind_name(), node.kind());
            }
        }
    }
}
