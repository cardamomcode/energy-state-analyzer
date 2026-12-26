//! # Traversal
//!
//! Walking a syntax tree without recursion, so the depth of the source never becomes the depth of
//! the call stack.

use esa_grammars::{Node, NodeKind, TreeCursor};

/// One step of a depth-first walk: a node is entered before its children and left after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step<'tree> {
    Enter(Node<'tree>),
    Leave(Node<'tree>),
}

/// A depth-first walk over a node and all its descendants, anonymous tokens included, with
/// children in source order.
///
/// decision: the walk keeps the nodes above where it stands. The parser finds a node's parent by
/// descending from the root, so a detector that climbs from every node it visits pays the depth
/// of the tree for each step up, and an F# block is as deep as it has statements.
/// invariant: every `Enter` is matched by exactly one later `Leave` of the same node, and the
/// steps between them belong to that node's descendants.
pub struct Walk<'tree> {
    cursor: TreeCursor<'tree>,
    state: State<'tree>,
    ancestors: Vec<Node<'tree>>,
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
        ancestors: Vec::new(),
        skip_children: false,
    }
}

impl<'tree> Walk<'tree> {
    /// The nodes around the node of the most recent step, from the root of the walk down to its
    /// parent. Empty before the first step and for the root.
    pub fn ancestors(&self) -> &[Node<'tree>] {
        &self.ancestors
    }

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
            State::After(Step::Enter(parent)) if !skip && self.cursor.goto_first_child() => {
                self.ancestors.push(parent);
                Step::Enter(self.cursor.node())
            }
            State::After(Step::Enter(node)) => Step::Leave(node),
            State::After(Step::Leave(_)) if self.ancestors.is_empty() => {
                self.state = State::Finished;
                return None;
            }
            State::After(Step::Leave(_)) if self.cursor.goto_next_sibling() => {
                Step::Enter(self.cursor.node())
            }
            State::After(Step::Leave(_)) => {
                self.cursor.goto_parent();
                self.ancestors.pop();
                Step::Leave(self.cursor.node())
            }
        };
        self.state = State::After(step);
        Some(step)
    }
}

/// The parent of `node`, found from a node known to be around it. Where `around` is not around
/// it, the parser's own search from the root answers.
///
/// decision: the parser keeps no parents and finds one by descending from the root of the
/// tree, which costs the depth of the node and the width of every level on the way. Starting
/// at a node nearby costs only what lies between the two.
pub fn parent_below<'tree>(around: Node<'tree>, node: Node<'tree>) -> Option<Node<'tree>> {
    let mut above = around;
    while let Some(next) = above.child_with_descendant(node) {
        if next == node {
            return Some(above);
        }
        above = next;
    }
    node.parent()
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
    COMMENT_KINDS.contains(&node.kind_name())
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
        .any(|child| !child.is_named() && child.kind_name() == token)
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
        .find(|child| child.kind_name() == kind)
}

/// The first direct named child of a node that has the kind `kind`.
pub fn named_child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    named_children(node)
        .into_iter()
        .find(|child| child.kind_name() == kind)
}

/// Whether a node has the kind an adapter names; never, when the adapter names none because
/// its grammar has no such node.
pub fn has_kind(node: Node, kind: Option<&str>) -> bool {
    kind == Some(node.kind_name())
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
                Step::Enter(node) => format!("+{}", node.kind_name()),
                Step::Leave(node) => format!("-{}", node.kind_name()),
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
    fn a_walk_knows_the_nodes_around_each_step_from_its_root_down() {
        let parsed = ParsedSource::parse(Grammar::Python, "x = 1\ny = 2\n").unwrap();
        let mut steps = walk(parsed.tree().root_node());
        assert!(steps.ancestors().is_empty());

        let mut around = Vec::new();
        while let Some(step) = steps.next() {
            let (Step::Enter(node) | Step::Leave(node)) = step;
            let kinds: Vec<&str> = steps
                .ancestors()
                .iter()
                .map(|above| above.kind_name())
                .collect();
            let climbed: Vec<&str> = std::iter::successors(node.parent(), Node::parent)
                .map(|above| above.kind_name())
                .collect();
            assert_eq!(kinds.iter().rev().copied().collect::<Vec<_>>(), climbed);
            if matches!(step, Step::Enter(_)) && node.kind_name() == "integer" {
                around.push(kinds.join(" > "));
            }
        }

        assert_eq!(around, ["module > expression_statement > assignment"; 2]);
    }

    #[test]
    fn a_parent_found_from_a_node_around_is_the_parent_the_parser_finds() {
        let source = "def f(x):\n    if x:\n        return [1, (2, 3)]\n    return 4\n";
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        let root = parsed.tree().root_node();
        let function = root.child(0).unwrap();

        for step in walk(function) {
            let Step::Enter(node) = step else { continue };
            assert_eq!(
                parent_below(function, node),
                node.parent(),
                "{}",
                node.kind_name()
            );
            assert_eq!(parent_below(root, node), node.parent());
        }
        let elsewhere = find_descendant(root, |node| node.kind_name() == "integer").unwrap();
        let condition = find_descendant(root, |node| node.kind_name() == "identifier").unwrap();
        assert_eq!(parent_below(elsewhere, condition), condition.parent());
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
                    trace.push(format!("+{}", node.kind_name()));
                    if node.kind_name() == "expression_statement" {
                        steps.skip_children();
                    }
                }
                Step::Leave(node) => trace.push(format!("-{}", node.kind_name())),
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
