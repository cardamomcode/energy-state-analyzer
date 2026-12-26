//! # Call syntax
//!
//! Where an argument sits in a call, for the grammars that put the arguments of a call in one
//! list node directly under it, and a call as one value: what is called and what is passed.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::traversal::{Step, named_children, walk};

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
            list.kind_name() == self.list
                && list
                    .parent()
                    .is_some_and(|call| call.kind_name() == self.call)
        })
    }

    /// Whether a node, already known to be an argument, is the only one of its list.
    pub fn is_sole(&self, node: Node) -> bool {
        node.parent()
            .is_some_and(|list| list.named_child_count() == 1)
    }
}

/// One call as it is written: what is called and what is passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite<'tree> {
    /// The callee as written, without whitespace, when it is a name or a path of names:
    /// `save`, `json.dumps`, `fs::read`, `self.store`. `None` for any other callee, such as the
    /// result of another call.
    pub name: Option<String>,
    /// The member the call invokes on a receiver, whatever the receiver is: `trim` in
    /// `name().trim()`.
    pub method: Option<String>,
    /// The value the method is invoked on, as the node the call holds for it: the call
    /// `name()` in `name().trim()`. `None` where the call invokes no member.
    pub receiver: Option<Node<'tree>>,
    /// What is passed, in source order.
    pub arguments: Vec<Argument<'tree>>,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argument<'tree> {
    /// The name the argument is passed by, when the call site states one.
    pub label: Option<String>,
    pub value: Node<'tree>,
}

impl<'tree> Argument<'tree> {
    /// An argument passed by position.
    pub fn positional(value: Node<'tree>) -> Self {
        Self { label: None, value }
    }
}

/// How a grammar with a call node and an argument list under it spells a call.
pub struct CallSyntax {
    pub arguments: ArgumentList,
    /// Every named kind a callee that is a name or a path of names may hold.
    pub name_kinds: &'static [&'static str],
    /// The kinds of a member access. The member is its last named child.
    pub member_kinds: &'static [&'static str],
    /// The name and the value of one element of the argument list.
    pub argument: for<'tree> fn(Node<'tree>, &ParsedSource) -> Argument<'tree>,
}

impl CallSyntax {
    /// The call a node is, when it is one.
    ///
    /// invariant: the callee is the `function` field of the call, or its first named child in a
    /// grammar that names no field. A call without an argument list has no arguments.
    pub fn site<'tree>(&self, node: Node<'tree>, parsed: &ParsedSource) -> Option<CallSite<'tree>> {
        if node.kind_name() != self.arguments.call {
            return None;
        }
        let callee = node
            .child_by_field_name("function")
            .or_else(|| node.named_child(0))?;
        let arguments = named_children(node)
            .into_iter()
            .find(|child| child.kind_name() == self.arguments.list)
            .map(|list| {
                named_children(list)
                    .into_iter()
                    .filter(|element| !element.kind_name().contains("comment"))
                    .map(|element| (self.argument)(element, parsed))
                    .collect()
            })
            .unwrap_or_default();
        let member_access = self
            .member_kinds
            .contains(&callee.kind_name())
            .then(|| named_children(callee));
        let method = member_access
            .as_ref()
            .and_then(|parts| parts.last())
            .map(|member| parsed.text_of(*member));
        let receiver = member_access
            .as_ref()
            .filter(|parts| parts.len() > 1)
            .and_then(|parts| parts.first().copied());
        Some(CallSite {
            name: path_text(callee, self.name_kinds, parsed),
            method,
            receiver,
            arguments,
        })
    }
}

/// The text of a node without whitespace, when every named node in it is of one of the kinds.
pub fn path_text(node: Node, kinds: &[&str], parsed: &ParsedSource) -> Option<String> {
    walk(node)
        .all(|step| match step {
            Step::Enter(inner) => !inner.is_named() || kinds.contains(&inner.kind_name()),
            Step::Leave(_) => true,
        })
        .then(|| parsed.text_of(node).split_whitespace().collect())
}

/// An element of an argument list that wraps its value: passed by the name `label` when the
/// call site states one. The value is the element's last named child.
pub fn wrapped_argument<'tree>(
    element: Node<'tree>,
    label: Option<Node<'tree>>,
    parsed: &ParsedSource,
) -> Argument<'tree> {
    Argument {
        label: label.map(|name| parsed.text_of(name)),
        value: named_children(element).last().copied().unwrap_or(element),
    }
}

/// An element of an argument list that is the value itself.
pub fn plain_argument<'tree>(element: Node<'tree>, _parsed: &ParsedSource) -> Argument<'tree> {
    Argument::positional(element)
}

/// Whether the last name of a path starts with an uppercase letter, as the name of a type or of
/// a case does by convention: `Meters`, `Pending::Expand`, `Shape.Circle`.
pub fn ends_in_type_name(name: &str) -> bool {
    name.rsplit(['.', ':'])
        .next()
        .and_then(|last| last.chars().next())
        .is_some_and(char::is_uppercase)
}

/// Whether the last name of a path is one of the given names: `new` in `Builder::new`.
pub fn ends_in_one_of(name: &str, last_names: &[&str]) -> bool {
    name.rsplit(['.', ':'])
        .next()
        .is_some_and(|last| last_names.contains(&last))
}
