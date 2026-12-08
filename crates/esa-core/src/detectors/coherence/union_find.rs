//! # Union-find
//!
//! Groups the items of a list, given pairs of items that belong together.

use crate::grouping::group_in_order;

/// A partition of the indices `0..size` into groups.
///
/// invariant: two indices are in one group exactly when a chain of `union` calls connects them.
pub struct UnionFind {
    parents: Vec<usize>,
}

impl UnionFind {
    /// Every index in a group of its own.
    pub fn new(size: usize) -> Self {
        Self {
            parents: (0..size).collect(),
        }
    }

    fn representative(&self, index: usize) -> usize {
        let mut current = index;
        while self.parents[current] != current {
            current = self.parents[current];
        }
        current
    }

    /// Put the groups of a pair of indices together.
    pub fn union(&mut self, pair: [usize; 2]) {
        let [first, second] = pair.map(|index| self.representative(index));
        self.parents[first] = second;
    }

    /// The groups, each with its indices ascending, ordered by their smallest index.
    pub fn groups(&self) -> Vec<Vec<usize>> {
        group_in_order(0..self.parents.len(), |index| self.representative(*index))
            .into_iter()
            .map(|(_, members)| members)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unions_connect_through_shared_members_and_the_rest_stand_alone() {
        let mut sets = UnionFind::new(5);
        sets.union([3, 1]);
        sets.union([1, 4]);

        assert_eq!(sets.groups(), [vec![0], vec![1, 3, 4], vec![2]]);
    }
}
