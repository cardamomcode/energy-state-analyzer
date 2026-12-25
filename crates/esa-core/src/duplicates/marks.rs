//! # Marks
//!
//! Which nodes of a file count as names, as literals, or not at all, for the shape of a piece
//! and for its tokens.

use std::collections::HashSet;

use esa_grammars::{Node, ParsedSource};

use super::Settings;
use super::dictated::Dictated;
use crate::languages::LanguageAdapter;
use crate::traversal::{Step, is_comment, named_children, walk};

/// The nodes of a file that are read as something other than their kind and children, by
/// their `Node::id`.
#[derive(Default)]
pub(super) struct Marks {
    /// No part of any fragment: the comments, documentation strings and imports, and the test
    /// scopes unless test files are included.
    pub(super) left_out: HashSet<usize>,
    /// One name each, whatever is inside them: the string and number literals.
    literals: HashSet<usize>,
    /// No fragment of their own, though a part of the fragments around them: what is dictated
    /// (`dictated`).
    pub(super) dictated: HashSet<usize>,
}

impl Marks {
    /// Whether a node is a name or a literal: a literal, or a named node without children.
    /// Keywords, operators, and punctuation are unnamed and belong to a shape as they are.
    pub(super) fn is_name(&self, node: Node) -> bool {
        self.literals.contains(&node.id()) || (node.child_count() == 0 && node.is_named())
    }

    /// Whether a node is read without its children.
    pub(super) fn is_opaque(&self, node: Node) -> bool {
        self.left_out.contains(&node.id()) || self.literals.contains(&node.id())
    }
}

/// The marks of a file.
///
/// invariant: nothing below a marked node is looked at, so a comment inside a test scope is not
/// marked, and neither is the escape inside a string.
/// invariant: nothing in a test scope or in a literal is dictated, since neither is entered.
/// decision: a statement that is only a string literal is documentation and is left out like a
/// comment. That is the Python docstring, and no supported language gives such a statement
/// work to do. Two functions are no less the same code for being described in other words.
/// decision: a literal is one name however its grammar builds it. A grammar that gives a string
/// no node for its text would otherwise make two strings the same code, and one that splits a
/// string at each escape would make its length a part of the shape.
pub(super) fn marks(
    parsed: &ParsedSource,
    language: &LanguageAdapter,
    settings: &Settings,
) -> Marks {
    let kinds = &language.kinds;
    let is_import = |kind: &str| {
        kinds.import_statement == Some(kind)
            || kinds.import_from_statement == Some(kind)
            || kinds.additional_import_kinds.contains(&kind)
    };
    let is_literal =
        |kind: &str| kinds.string_literals.contains(&kind) || kinds.number_literals.contains(&kind);
    let is_documentation = |node: Node| {
        is_comment(node)
            || (Some(node.kind()) == kinds.expression_statement
                && matches!(named_children(node)[..], [only] if kinds.string_literals.contains(&only.kind())))
    };
    let mut found = Marks::default();
    let mut dictated = Dictated::default();
    let mut steps = walk(parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let node = match step {
            Step::Enter(node) => node,
            Step::Leave(node) => {
                dictated.leave(node);
                continue;
            }
        };
        let is_test = !settings.include_test_files && (language.is_test_scope)(node, parsed);
        if is_documentation(node) || is_import(node.kind()) || is_test {
            found.left_out.insert(node.id());
            steps.skip_children();
        } else if is_literal(node.kind()) {
            found.literals.insert(node.id());
            steps.skip_children();
        } else if dictated.enter(node, parsed, language) {
            found.dictated.insert(node.id());
        }
    }
    found
}
