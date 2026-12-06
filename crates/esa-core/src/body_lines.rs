//! # Body lines
//!
//! How many source lines a body's work occupies: the distinct lines that hold at least one
//! character of the body that is neither whitespace nor inside a comment.

use std::collections::BTreeSet;
use std::ops::Range;

use esa_grammars::{Node, ParsedSource};

use crate::text::is_dotnet_whitespace;
use crate::traversal::{Step, walk};

const COMMENT_KINDS: [&str; 3] = ["comment", "line_comment", "block_comment"];
const LINE_FEED: u16 = 0x0A;

/// The spans, in UTF-16 units, of every comment at or below a node.
fn comment_spans(item: Node, parsed: &ParsedSource) -> Vec<Range<usize>> {
    walk(item)
        .filter_map(|step| match step {
            Step::Enter(node) if COMMENT_KINDS.contains(&node.kind()) => Some(parsed.span_of(node)),
            _ => None,
        })
        .collect()
}

/// The lines on which one item has a character that counts.
fn lines_of(item: Node, parsed: &ParsedSource) -> BTreeSet<usize> {
    let comments = comment_spans(item, parsed);
    let span = parsed.span_of(item);
    let mut line = parsed.start_of(item).line;
    let mut lines = BTreeSet::new();
    for (offset, unit) in span.clone().zip(parsed.units_of(item)) {
        if *unit == LINE_FEED {
            line += 1;
        } else if !is_dotnet_whitespace(*unit)
            && !comments.iter().any(|comment| comment.contains(&offset))
        {
            lines.insert(line);
        }
    }
    lines
}

/// The number of distinct lines the items occupy, blank lines and comments left out.
///
/// decision: the items are the body's statements, so a clause header and outer delimiters are
/// not counted, while everything nested in a statement is — a multi-line loop cannot pass for a
/// one-line body.
/// invariant: a line shared by two items counts once.
pub fn count(items: &[Node], parsed: &ParsedSource) -> usize {
    items
        .iter()
        .flat_map(|item| lines_of(*item, parsed))
        .collect::<BTreeSet<usize>>()
        .len()
}

#[cfg(test)]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::named_children;

    /// The body lines of a module's top-level statements.
    fn module_lines(source: &str) -> usize {
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        count(&named_children(parsed.tree().root_node()), &parsed)
    }

    #[test]
    fn blank_lines_and_comment_lines_are_not_counted() {
        assert_eq!(module_lines("a = 1\n\n# note\nb = 2  # trailing\n"), 2);
    }

    #[test]
    fn nested_lines_count_and_a_shared_line_counts_once() {
        assert_eq!(
            module_lines("for x in y:\n    # why\n    use(x)\n\n    more(x)\n"),
            3
        );
        assert_eq!(module_lines("a = 1; b = 2\n"), 1);
    }

    #[test]
    fn no_items_occupy_no_lines() {
        assert_eq!(module_lines(""), 0);
    }
}
