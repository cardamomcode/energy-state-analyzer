//! # Language test support
//!
//! What the unit tests under `languages/` share: finding a node of a kind in parsed source.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::ErrorHandlingRegion;
use crate::traversal::{Step, walk};

/// The first named node of the kind `kind`, in source order.
///
/// invariant: panics when the source has none, so a test names a kind its source holds.
#[cfg_attr(not(all_languages), allow(dead_code))]
pub fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
    for step in walk(parsed.tree().root_node()) {
        if let Step::Enter(node) = step
            && node.kind_name() == kind
            && node.is_named()
        {
            return node;
        }
    }
    panic!("no {kind} in the source");
}

/// The shape of an error boundary: how many items it protects, then the item count and whether
/// it is cleanup of each recovery body, in order.
#[cfg_attr(not(all_languages), allow(dead_code))]
pub fn boundary_shape(region: Option<ErrorHandlingRegion>) -> Option<(usize, Vec<(usize, bool)>)> {
    region.map(|region| {
        let bodies = region
            .recovery_bodies
            .iter()
            .map(|body| (body.items.len(), body.is_cleanup))
            .collect();
        (region.protected_items.len(), bodies)
    })
}
