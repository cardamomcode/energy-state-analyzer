//! # Erlang clauses
//!
//! What the Erlang adapter knows about functions. A function declaration holds one function
//! clause, and a `fun` holds one or more; each clause is a callable of its own.

use esa_grammars::{Node, ParsedSource};

use crate::languages::CallableView;
use crate::languages::structure::CallableRole;
use crate::traversal::{named_children, without_comments};

pub const FUN_DECL: &str = "fun_decl";
pub const ANONYMOUS_FUN: &str = "anonymous_fun";
pub const CLAUSE_BODY: &str = "clause_body";

/// The function clause a declaration holds.
pub fn declaration_clause(declaration: Node) -> Option<Node> {
    declaration
        .child_by_field_name("clause")
        .filter(|clause| clause.kind() == "function_clause")
}

fn field_items<'tree>(node: Node<'tree>, field: &str) -> Option<Vec<Node<'tree>>> {
    node.child_by_field_name(field).map(named_children)
}

fn name_of(clause: Node, parsed: &ParsedSource) -> Option<String> {
    clause
        .child_by_field_name("name")
        .map(|name| parsed.text_of(name))
}

/// The expressions of a body: those of a clause body itself, of a declaration's clause, or of a
/// clause's `body` field. A node without a body yields its own named children.
///
/// invariant: a comment is not an expression of a body; see `recovery_syntax`.
pub fn body_items(node: Node) -> Vec<Node> {
    let owner = match node.kind() {
        CLAUSE_BODY => return without_comments(named_children(node)),
        FUN_DECL => declaration_clause(node),
        _ => Some(node),
    };
    let items = owner
        .and_then(|owner| field_items(owner, "body"))
        .unwrap_or_else(|| named_children(node));
    without_comments(items)
}

fn clause_view<'tree>(
    anchor: Node<'tree>,
    clause: Node<'tree>,
    role: CallableRole,
    parsed: &ParsedSource,
) -> CallableView<'tree> {
    CallableView {
        anchor,
        body: clause.child_by_field_name("body").unwrap_or(clause),
        return_type_root: anchor,
        role,
        binding_name: name_of(clause, parsed),
        parameters: field_items(clause, "args").unwrap_or_default(),
    }
}

/// One callable per clause: the clause of a function declaration, anchored on the declaration,
/// and each clause of a `fun`, anchored on itself.
///
/// decision: a declaration holds one clause, and the clauses of one function are separate
/// declarations. Each gets its own view, so parameters, guards, and bodies stay with their
/// clause.
/// invariant: every argument pattern is a parameter, whatever its shape.
pub fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    match node.kind() {
        FUN_DECL => declaration_clause(node)
            .map(|clause| clause_view(node, clause, CallableRole::NamedDefinition, parsed))
            .into_iter()
            .collect(),
        ANONYMOUS_FUN => named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "fun_clause")
            .map(|clause| clause_view(clause, clause, CallableRole::InlineAnonymous, parsed))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(all(test, feature = "erlang"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Erlang, source).unwrap()
    }

    /// The first named node of the kind `kind`, in source order.
    fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && node.kind() == kind
                && node.is_named()
            {
                return node;
            }
        }
        panic!("no {kind} in the source");
    }

    #[test]
    fn a_declaration_is_one_callable_and_a_fun_is_one_per_clause() {
        let parsed = parse("f(A, {B, C}) -> G = fun(0) -> zero; (N) -> N end, G(A).");
        let named = callable_views(first(&parsed, FUN_DECL), &parsed);
        let anonymous = callable_views(first(&parsed, ANONYMOUS_FUN), &parsed);

        assert_eq!(named.len(), 1);
        assert_eq!(named[0].binding_name.as_deref(), Some("f"));
        assert_eq!(named[0].parameters.len(), 2);
        assert_eq!(
            anonymous
                .iter()
                .map(|view| (view.role, view.parameters.len()))
                .collect::<Vec<_>>(),
            [
                (CallableRole::InlineAnonymous, 1),
                (CallableRole::InlineAnonymous, 1)
            ]
        );
    }
}
