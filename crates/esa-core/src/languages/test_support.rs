//! # Language test support
//!
//! What the unit tests under `languages/` share: finding a node of a kind in parsed source.

use esa_grammars::{Node, ParsedSource};

use crate::traversal::{Step, walk};

/// The first named node of the kind `kind`, in source order.
///
/// invariant: panics when the source has none, so a test names a kind its source holds.
#[cfg_attr(not(all_languages), allow(dead_code))]
pub fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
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
