//! # Reference cohesion
//!
//! Groups callables that name one another in their bodies: a helper and its caller are one unit.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::{Node, ParsedSource};

use super::union_find::UnionFind;
use crate::languages::CallableView;
use crate::traversal::{Step, walk};

/// The text of every token beneath a node, anonymous tokens included.
pub fn leaf_texts(node: Node, parsed: &ParsedSource) -> BTreeSet<String> {
    walk(node)
        .filter_map(|step| match step {
            Step::Enter(leaf) if leaf.child_count() == 0 => Some(parsed.text_of(leaf)),
            _ => None,
        })
        .collect()
}

/// The callables grouped by reference, largest group first and otherwise in source order of each
/// group's first member; members keep source order. A callable that neither names nor is named by
/// another stands alone.
///
/// decision: a reference in either direction joins two callables, whichever is written first.
/// invariant: a reference is a token equal to another callable's name; when two callables share a
/// name, the token refers to the later one.
pub fn reference_groups<'a, 'tree>(
    callables: &[&'a CallableView<'tree>],
    parsed: &ParsedSource,
) -> Vec<Vec<&'a CallableView<'tree>>> {
    let index_by_name: BTreeMap<&str, usize> = callables
        .iter()
        .enumerate()
        .filter_map(|(index, callable)| Some((callable.binding_name.as_deref()?, index)))
        .collect();
    let mut groups = UnionFind::new(callables.len());
    for (index, callable) in callables.iter().enumerate() {
        for token in callable.bodies().flat_map(|body| leaf_texts(body, parsed)) {
            if let Some(other) = index_by_name
                .get(token.as_str())
                .filter(|other| **other != index)
            {
                groups.union([index, *other]);
            }
        }
    }
    let mut grouped: Vec<Vec<&CallableView>> = groups
        .groups()
        .into_iter()
        .map(|members| members.into_iter().map(|index| callables[index]).collect())
        .collect();
    grouped.sort_by_key(|group| std::cmp::Reverse(group.len()));
    grouped
}

/// The share of callables in the first, largest group; zero when there are none.
pub fn largest_group_share(groups: &[Vec<&CallableView>]) -> f64 {
    let total: usize = groups.iter().map(Vec::len).sum();
    groups
        .first()
        .map_or(0.0, |largest| largest.len() as f64 / total as f64)
}
