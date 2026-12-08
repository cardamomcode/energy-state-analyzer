//! # Grouping
//!
//! Items collected under a key, in the order the keys first occur.

/// The items grouped by `key`, each group in item order, the groups in the order their keys first
/// occur.
///
/// invariant: two keys are the same group when they compare equal, found by a linear search: the
/// groups of one file are few.
pub fn group_in_order<T, K: PartialEq>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> Vec<(K, Vec<T>)> {
    let mut groups: Vec<(K, Vec<T>)> = Vec::new();
    for item in items {
        let item_key = key(&item);
        match groups.iter_mut().find(|(known, _)| *known == item_key) {
            Some((_, members)) => members.push(item),
            None => groups.push((item_key, vec![item])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_come_in_the_order_their_keys_first_occur() {
        let groups = group_in_order(["b1", "a1", "b2", "c1", "a2"], |item| item.as_bytes()[0]);
        assert_eq!(
            groups,
            [
                (b'b', vec!["b1", "b2"]),
                (b'a', vec!["a1", "a2"]),
                (b'c', vec!["c1"]),
            ]
        );
    }

    #[test]
    fn nothing_is_no_group() {
        assert!(group_in_order(Vec::<u8>::new(), |item| *item).is_empty());
    }
}
