//! # Erlang clauses
//!
//! What the Erlang adapter knows about functions. A function declaration holds one function
//! clause, and a `fun` holds one or more; each clause is a callable of its own.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::CallableView;
use crate::languages::structure::CallableRole;
use crate::traversal::{code_children, is_comment, named_children, without_comments};

pub const FUN_DECL: &str = "fun_decl";
pub const ANONYMOUS_FUN: &str = "anonymous_fun";
pub const CLAUSE_BODY: &str = "clause_body";

/// The function clause a declaration holds.
pub fn declaration_clause(declaration: Node) -> Option<Node> {
    declaration
        .child_by_field_name("clause")
        .filter(|clause| clause.kind_name() == "function_clause")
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
    let owner = match node.kind_name() {
        CLAUSE_BODY => return code_children(node),
        FUN_DECL => declaration_clause(node),
        _ => Some(node),
    };
    let items = owner
        .and_then(|owner| field_items(owner, "body"))
        .unwrap_or_else(|| named_children(node));
    without_comments(items)
}

/// The name and the number of arguments of a clause: what makes two declarations one function.
fn signature_of(clause: Node, parsed: &ParsedSource) -> Option<(String, usize)> {
    let arguments = field_items(clause, "args").unwrap_or_default();
    name_of(clause, parsed).map(|name| (name, arguments.len()))
}

/// Whether a declaration is a further clause of the function the declaration before it began: the
/// declaration before it, comments aside, has the same name and the same number of arguments.
///
/// decision: the grammar makes each clause of a function its own declaration. They are measured as
/// one function, as a reader sees it, so a function that dispatches by clause reports its whole
/// complexity and counts once.
/// invariant: the clauses of one function are adjacent in Erlang, so only the declaration
/// directly before is compared.
fn continues_function(declaration: Node, parsed: &ParsedSource) -> bool {
    let previous = std::iter::successors(declaration.prev_named_sibling(), |sibling| {
        sibling.prev_named_sibling()
    })
    .find(|sibling| !is_comment(*sibling));
    let own = declaration_clause(declaration).and_then(|clause| signature_of(clause, parsed));
    own.is_some()
        && previous
            .filter(|sibling| sibling.kind_name() == FUN_DECL)
            .and_then(declaration_clause)
            .and_then(|clause| signature_of(clause, parsed))
            == own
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
        continues: false,
        more_bodies: Vec::new(),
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
    match node.kind_name() {
        FUN_DECL => declaration_clause(node)
            .map(|clause| CallableView {
                continues: continues_function(node, parsed),
                ..clause_view(node, clause, CallableRole::NamedDefinition, parsed)
            })
            .into_iter()
            .collect(),
        ANONYMOUS_FUN => named_children(node)
            .into_iter()
            .filter(|child| child.kind_name() == "fun_clause")
            .map(|clause| clause_view(clause, clause, CallableRole::InlineAnonymous, parsed))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(all(test, feature = "erlang"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Erlang, source).unwrap()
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

    #[test]
    fn a_declaration_continues_the_one_before_it_with_the_same_name_and_arity() {
        let parsed = parse("f(0) -> a;\n% between\nf(1) -> b;\nf(_, _) -> c;\ng(_) -> d.\n");
        let mut continues = Vec::new();
        for step in crate::traversal::walk(parsed.tree().root_node()) {
            if let crate::traversal::Step::Enter(node) = step
                && node.kind_name() == FUN_DECL
            {
                continues.push(callable_views(node, &parsed)[0].continues);
            }
        }
        assert_eq!(continues, [false, true, false, false]);
    }
}
