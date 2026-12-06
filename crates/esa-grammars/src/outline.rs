//! # Outline
//!
//! A parse tree as text, one line per node. Two trees are the same exactly when their outlines are
//! equal, which is how the native grammars are compared with the bundled WebAssembly ones.

use std::fmt::Write as _;

use crate::source::ParsedSource;

/// Render every node of the tree in document order, indented one space per level:
///
/// ```text
/// <indent><field>:<kind> [<flags>] <start line>:<start column>-<end line>:<end column>
/// ```
///
/// `field` is empty for a child without a field name. `flags` holds `n` for a named node, `M` for
/// a missing one, `E` for an error node, and `X` for an extra, in that order.
///
/// invariant: `dump-wasm.mjs` writes the same format from `web-tree-sitter`; change both together.
pub fn outline(parsed: &ParsedSource) -> String {
    let mut lines = String::new();
    let mut cursor = parsed.tree().walk();
    let mut depth = 0;
    loop {
        let node = cursor.node();
        let flags = [
            (node.is_named(), 'n'),
            (node.is_missing(), 'M'),
            (node.is_error(), 'E'),
            (node.is_extra(), 'X'),
        ];
        let flags: String = flags
            .iter()
            .filter(|(set, _)| *set)
            .map(|(_, flag)| *flag)
            .collect();
        let (start, end) = (parsed.start_of(node), parsed.end_of(node));
        // Writing to a String cannot fail.
        let _ = writeln!(
            lines,
            "{}{}:{} [{flags}] {}:{}-{}:{}",
            " ".repeat(depth),
            cursor.field_name().unwrap_or(""),
            node.kind(),
            start.line,
            start.column,
            end.line,
            end.column,
        );

        if cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return lines;
            }
            depth -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Grammar;

    #[test]
    fn an_outline_lists_every_node_with_field_flags_and_span() {
        let parsed = ParsedSource::parse(Grammar::Python, "x = 1 # é\n").unwrap();
        let expected = "\
:module [n] 0:0-1:0
 :expression_statement [n] 0:0-0:5
  :assignment [n] 0:0-0:5
   left:identifier [n] 0:0-0:1
   := [] 0:2-0:3
   right:integer [n] 0:4-0:5
 :comment [nX] 0:6-0:9
";
        assert_eq!(outline(&parsed), expected);
    }

    #[test]
    fn missing_and_error_nodes_are_flagged() {
        let text =
            outline(&ParsedSource::parse(Grammar::Python, "def f(:\n    return 1\n").unwrap());
        assert!(
            text.lines()
                .any(|line| line.contains("[nE]") || line.contains("[M]") || line.contains("[nM]"))
        );
    }
}
