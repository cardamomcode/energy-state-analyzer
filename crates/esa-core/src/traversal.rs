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
    state: State<'tree>,
    depth: usize,
    skip_children: bool,
}

/// Where the walk stands: what it returned last decides what comes next.
enum State<'tree> {
    NotStarted(Node<'tree>),
    After(Step<'tree>),
    Finished,
}

/// Walk `root` and everything beneath it.
pub fn walk(root: Node<'_>) -> Walk<'_> {
    Walk {
        cursor: root.walk(),
        state: State::NotStarted(root),
        depth: 0,
        skip_children: false,
    }
}

impl Walk<'_> {
    /// Do not descend into the node most recently entered: its `Leave` is the next step.
    ///
    /// invariant: only meaningful directly after an `Enter`; the request is spent by the next step.
    pub fn skip_children(&mut self) {
        self.skip_children = true;
    }
}

impl<'tree> Iterator for Walk<'tree> {
    type Item = Step<'tree>;

    fn next(&mut self) -> Option<Self::Item> {
        let skip = std::mem::take(&mut self.skip_children);
        let step = match self.state {
            State::Finished => return None,
            State::NotStarted(root) => Step::Enter(root),
            State::After(Step::Enter(_)) if !skip && self.cursor.goto_first_child() => {
                self.depth += 1;
                Step::Enter(self.cursor.node())
            }
            State::After(Step::Enter(node)) => Step::Leave(node),
            State::After(Step::Leave(_)) if self.depth == 0 => {
                self.state = State::Finished;
                return None;
            }
            State::After(Step::Leave(_)) if self.cursor.goto_next_sibling() => {
                Step::Enter(self.cursor.node())
            }
            State::After(Step::Leave(_)) => {
                self.cursor.goto_parent();
                self.depth -= 1;
                Step::Leave(self.cursor.node())
            }
        };
        self.state = State::After(step);
        Some(step)
    }
}

/// The direct children of a node, anonymous tokens included, in source order.
pub fn children<'tree>(node: Node<'tree>) -> Vec<Node<'tree>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// The node kinds the supported grammars give a comment.
const COMMENT_KINDS: [&str; 4] = ["comment", "line_comment", "block_comment", "xml_doc"];

/// Whether a node is a comment, in any supported language and of either form (`//` or `/* */`).
pub fn is_comment(node: Node) -> bool {
    COMMENT_KINDS.contains(&node.kind())
}

/// The nodes of a list that are not comments, in their order.
pub fn without_comments<'tree>(nodes: Vec<Node<'tree>>) -> Vec<Node<'tree>> {
    nodes
        .into_iter()
        .filter(|node| !is_comment(*node))
        .collect()
}

/// The first node that satisfies `predicate`, in source order, `root` included.
pub fn find_descendant<'tree>(
    root: Node<'tree>,
    predicate: impl Fn(Node) -> bool,
) -> Option<Node<'tree>> {
    walk(root).find_map(|step| match step {
        Step::Enter(node) if predicate(node) => Some(node),
        _ => None,
    })
}

/// The named children of a node that are not comments, in source order.
pub fn code_children<'tree>(node: Node<'tree>) -> Vec<Node<'tree>> {
    without_comments(named_children(node))
}

/// Whether a node has the keyword or punctuation `token` as a direct child. A named node of the
/// same kind does not count.
pub fn has_token(node: Node, token: &str) -> bool {
    children(node)
        .into_iter()
        .any(|child| !child.is_named() && child.kind() == token)
}

/// The first node of `kind` that is a direct child of `root` or, failing that, of a descendant,
/// trying descendants in source order.
///
/// decision: direct children are tried before descending, because a grammar may place what is
/// looked for, such as a function's parameters, one level below the definition while most have
/// it directly under it.
/// tradeoff: a root without such a node of its own yields the first one below it, which may be
/// another definition's. An adapter whose grammar can place another's first reads its own.
pub fn nearest_child_of_kind<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    walk(root).find_map(|step| match step {
        Step::Enter(node) => child_of_kind(node, kind),
        Step::Leave(_) => None,
    })
}

/// The first direct child of a node that has the kind `kind`.
pub fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == kind)
}

/// The first direct named child of a node that has the kind `kind`.
pub fn named_child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    named_children(node)
        .into_iter()
        .find(|child| child.kind() == kind)
}

/// Whether a node has the kind an adapter names; never, when the adapter names none because
/// its grammar has no such node.
pub fn has_kind(node: Node, kind: Option<&str>) -> bool {
    kind == Some(node.kind())
}

/// The direct named children of a node in source order.
pub fn named_children<'tree>(node: Node<'tree>) -> Vec<Node<'tree>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

#[cfg(all_languages)]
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

    #[test]
    fn skipping_children_goes_straight_to_the_leave_of_the_entered_node() {
        let parsed = ParsedSource::parse(Grammar::Python, "x = 1\ny = 2\n").unwrap();
        let mut steps = walk(parsed.tree().root_node());
        let mut trace = Vec::new();
        while let Some(step) = steps.next() {
            match step {
                Step::Enter(node) => {
                    trace.push(format!("+{}", node.kind()));
                    if node.kind() == "expression_statement" {
                        steps.skip_children();
                    }
                }
                Step::Leave(node) => trace.push(format!("-{}", node.kind())),
            }
        }

        assert_eq!(
            trace,
            [
                "+module",
                "+expression_statement",
                "-expression_statement",
                "+expression_statement",
                "-expression_statement",
                "-module"
            ]
        );
    }
}
