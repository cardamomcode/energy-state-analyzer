//! # Recovery syntax
//!
//! Error boundaries in the grammars that spell them as a `try` node with a block and clause
//! children: Python, TypeScript, C#, C++, and Kotlin. An adapter states its node kinds; the
//! reading of a boundary and of a body's statements is the same for all of them.

use esa_grammars::{Node, NodeKind};

use super::{ErrorHandlingRegion, RecoveryBody};
use crate::traversal::{code_children, named_children};

/// The node kinds of one grammar's `try` construct and of the bodies around it.
pub struct RecoverySyntax {
    /// The node that forms an error boundary.
    pub try_kind: &'static str,
    /// The node that holds the statements of a body.
    pub block: &'static str,
    /// Kinds that stand between a definition and its block, such as Kotlin's function body.
    pub block_wrappers: &'static [&'static str],
    /// The clauses whose bodies are recovery or cleanup work.
    pub recovery_clauses: &'static [&'static str],
}

/// How the kind of a cleanup clause begins in these grammars: `finally_clause` or
/// `finally_block`. Every other recovery clause is a handler.
const CLEANUP_PREFIX: &str = "finally";

/// The statements among a node's named children.
///
/// decision: a comment is not a statement, in any language. Counting it would make the size of
/// a body, and so the findings, depend on how much it is commented. The adapters that read
/// their boundaries themselves (Erlang, F#) leave comments out the same way.
fn statements(node: Node) -> Vec<Node> {
    code_children(node)
}

impl RecoverySyntax {
    /// The statements of a node's body: those of its block, looking through the block wrappers,
    /// or of the node itself when it has no block.
    pub fn body_items<'tree>(&self, node: Node<'tree>) -> Vec<Node<'tree>> {
        let mut owner = node;
        loop {
            let parts = named_children(owner);
            if let Some(block) = parts.iter().find(|part| part.kind_name() == self.block) {
                return statements(*block);
            }
            match parts
                .iter()
                .find(|part| self.block_wrappers.contains(&part.kind_name()))
            {
                Some(wrapper) => owner = *wrapper,
                None => return statements(owner),
            }
        }
    }

    /// The error boundary a `try` node forms, or `None` for any other node and for a `try`
    /// without a protected block.
    pub fn error_handling_region<'tree>(
        &self,
        node: Node<'tree>,
    ) -> Option<ErrorHandlingRegion<'tree>> {
        if node.kind_name() != self.try_kind {
            return None;
        }
        let parts = named_children(node);
        let protected = statements(*parts.iter().find(|part| part.kind_name() == self.block)?);
        let recovery_bodies: Vec<RecoveryBody> = parts
            .into_iter()
            .filter(|part| self.recovery_clauses.contains(&part.kind_name()))
            .map(|clause| RecoveryBody {
                anchor: clause,
                items: self.body_items(clause),
                is_cleanup: clause.kind_name().starts_with(CLEANUP_PREFIX),
            })
            .collect();
        Some(ErrorHandlingRegion {
            anchor: node,
            protected_items: protected,
            recovery_bodies,
        })
    }
}
