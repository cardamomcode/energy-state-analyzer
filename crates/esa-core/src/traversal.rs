//! # Traversal
//!
//! Walking a syntax tree without recursion, so the depth of the source never becomes the depth of
//! the call stack.

use esa_grammars::{Node, TreeCursor};

/// One step of a depth-first walk: a node is entered before its children and left after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'tree> {
    Enter(Node<'tree>),
    Leave(Node<'tree>),
}

/// A depth-first walk over a node and all its descendants, anonymous tokens included, with
/// children in source order.
///
/// invariant: every `Enter` is matched by exactly one later `Leave` of the same node, and the
/// steps between them belong to that node's descendants.
pub struct Walk<'tree> {
    cursor: TreeCursor<'tree>,
    next: Option<Step<'tree>>,
    depth: usize,
}

/// Walk `root` and everything beneath it.
pub fn walk(root: Node<'_>) -> Walk<'_> {
    Walk {
        cursor: root.walk(),
        next: Some(Step::Enter(root)),
        depth: 0,
    }
}

impl<'tree> Iterator for Walk<'tree> {
    type Item = Step<'tree>;

    fn next(&mut self) -> Option<Self::Item> {
        let step = self.next.take()?;
        self.next = match step {
            Step::Enter(node) if self.cursor.goto_first_child() => {
                self.depth += 1;
                let _ = node;
                Some(Step::Enter(self.cursor.node()))
            }
            Step::Enter(node) => Some(Step::Leave(node)),
            Step::Leave(_) if self.depth == 0 => None,
            Step::Leave(_) if self.cursor.goto_next_sibling() => {
                Some(Step::Enter(self.cursor.node()))
            }
            Step::Leave(_) => {
                self.cursor.goto_parent();
                self.depth -= 1;
                Some(Step::Leave(self.cursor.node()))
            }
        };
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;

    #[test]
    fn a_walk_enters_parents_before_children_and_leaves_them_after() {
        let parsed = ParsedSource::parse(Grammar::Python, "x = 1\n").unwrap();
        let trace: Vec<String> = walk(parsed.tree().root_node())
            .map(|step| match step {
                Step::Enter(node) => format!("+{}", node.kind()),
                Step::Leave(node) => format!("-{}", node.kind()),
            })
            .collect();

        assert_eq!(
            trace,
            [
                "+module",
                "+expression_statement",
                "+assignment",
                "+identifier",
                "-identifier",
                "+=",
                "-=",
                "+integer",
                "-integer",
                "-assignment",
                "-expression_statement",
                "-module"
            ]
        );
    }

    #[test]
    fn a_walk_from_an_inner_node_stays_inside_it() {
        let parsed = ParsedSource::parse(Grammar::Python, "x = 1\ny = 2\n").unwrap();
        let first = parsed.tree().root_node().child(0).unwrap();

        let steps: Vec<Step> = walk(first).collect();

        assert_eq!(steps.first(), Some(&Step::Enter(first)));
        assert_eq!(steps.last(), Some(&Step::Leave(first)));
        assert!(steps.iter().all(|step| match step {
            Step::Enter(node) | Step::Leave(node) => node.end_byte() <= first.end_byte(),
        }));
    }
}
