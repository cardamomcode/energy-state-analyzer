//! # Marks
//!
//! Which nodes of a file count as names, as literals, or not at all, for the shape of a piece
//! and for its tokens.

use std::collections::HashSet;

use esa_grammars::{Node, NodeKind, ParsedSource};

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

/// What says of a node how it is read: the language, the file, and the settings.
struct Reader<'file> {
    parsed: &'file ParsedSource,
    language: &'file LanguageAdapter,
    settings: &'file Settings,
}

impl Reader<'_> {
    fn is_import(&self, node: Node) -> bool {
        let kinds = &self.language.kinds;
        let kind = node.kind_name();
        kinds.import_statement == Some(kind)
            || kinds.import_from_statement == Some(kind)
            || kinds.additional_import_kinds.contains(&kind)
    }

    fn is_string(&self, node: Node) -> bool {
        self.language
            .kinds
            .string_literals
            .contains(&node.kind_name())
    }

    fn is_literal(&self, node: Node) -> bool {
        let numbers = self.language.kinds.number_literals;
        node.is_named() && (self.is_string(node) || numbers.contains(&node.kind_name()))
    }

    /// Whether a node is a comment, or a statement that is only a string without code in it.
    fn is_documentation(&self, node: Node) -> bool {
        let is_plain = |string: Node| {
            self.is_string(string)
                && !(self.language.is_formatted_or_interpolated_string)(string, self.parsed)
        };
        let is_bare_string = || {
            Some(node.kind_name()) == self.language.kinds.expression_statement
                && matches!(named_children(node)[..], [only] if is_plain(only))
        };
        is_comment(node) || is_bare_string()
    }

    fn is_test(&self, node: Node) -> bool {
        !self.settings.include_test_files && (self.language.is_test_scope)(node, self.parsed)
    }

    /// Whether a node is no part of any fragment.
    fn is_left_out(&self, node: Node) -> bool {
        self.is_documentation(node) || self.is_import(node) || self.is_test(node)
    }

    /// Walk the file and mark its nodes.
    fn marks(&self) -> Marks {
        let mut found = Marks::default();
        let mut dictated = Dictated::default();
        let mut steps = walk(self.parsed.tree().root_node());
        while let Some(step) = steps.next() {
            let node = match step {
                Step::Enter(node) => node,
                Step::Leave(node) => {
                    dictated.leave(node);
                    continue;
                }
            };
            let opaque = if self.is_left_out(node) {
                found.left_out.insert(node.id())
            } else {
                if dictated.enter(node, self.parsed, self.language) {
                    found.dictated.insert(node.id());
                }
                self.is_literal(node) && found.literals.insert(node.id())
            };
            if opaque {
                steps.skip_children();
            }
        }
        found
    }
}

/// The marks of a file.
///
/// invariant: nothing below a marked node is looked at, so a comment inside a test scope is not
/// marked, and neither is the escape inside a string.
/// invariant: nothing in a test scope is dictated, since it is not entered. A literal is
/// dictated where it stands, as a default value in a signature does, and nothing inside it is
/// looked at.
/// invariant: a literal is a named node. The keyword `number` in a TypeScript annotation has
/// the kind text of a number literal and is a keyword, not a literal.
/// decision: a statement that is only a string literal is documentation and is left out like a
/// comment. That is the Python docstring. Two functions are no less the same code for being
/// described in other words.
/// invariant: a string that holds code, an f-string or a template with a substitution, is no
/// documentation: the calls in it run, so it is a statement like any other.
/// decision: a literal is one name however its grammar builds it. A grammar that gives a string
/// no node for its text would otherwise make two strings the same code, and one that splits a
/// string at each escape would make its length a part of the shape.
pub(super) fn marks(
    parsed: &ParsedSource,
    language: &LanguageAdapter,
    settings: &Settings,
) -> Marks {
    Reader {
        parsed,
        language,
        settings,
    }
    .marks()
}
