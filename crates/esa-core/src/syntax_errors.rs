//! # Syntax errors
//!
//! Detectors read whatever tree the parser recovered. Where part of a file could not be parsed,
//! the code in the damaged region is invisible to them, and a report without findings would look
//! the same as a report for clean code. This module turns that condition into one finding at the
//! first damaged location, so an incomplete analysis is never presented as a clean one.

use esa_grammars::{Node, ParsedSource};

use crate::violation::{Rule, Severity, Violation};

const INCOMPLETE_ANALYSIS_MESSAGE: &str = "Syntax error: the parser could not read this file completely, starting here, so other findings may be missing. Fix the syntax and re-run. If this code compiles, the bundled grammar does not support the construct: add `esa-ignore: syntax-error` with a reason.";

/// Report a tree that contains parser errors as one low-severity finding at the first of them.
///
/// decision: one finding per file, not one per error node — a single typo often produces a cascade
/// of recovery nodes, and what a reader needs is "this file was not fully analyzed".
/// tradeoff: severity is low, so a damaged file is visible in every report without changing the
/// exit code; the grammars reject a small share of valid code, which a blocking severity would
/// turn into a failure the user cannot fix.
pub fn syntax_error_findings(parsed: &ParsedSource) -> Vec<Violation> {
    let root = parsed.tree().root_node();
    if !root.has_error() {
        return Vec::new();
    }
    let start = parsed.start_of(first_error_node(root).unwrap_or(root));
    vec![Violation {
        line: start.line,
        column: start.column,
        rule: Rule::SyntaxError,
        severity: Severity::Low,
        message: INCOMPLETE_ANALYSIS_MESSAGE.to_owned(),
        hotspots: Vec::new(),
        measure: None,
    }]
}

/// The first node, in source order, where the parser gave up or inserted missing syntax.
///
/// invariant: only subtrees the parser marked as containing an error are searched.
fn first_error_node(root: Node<'_>) -> Option<Node<'_>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            return Some(node);
        }
        let mut cursor = node.walk();
        let damaged: Vec<Node> = node.children(&mut cursor).filter(Node::has_error).collect();
        pending.extend(damaged.into_iter().rev());
    }
    None
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use esa_grammars::Grammar;

    use super::*;

    fn findings(source: &str) -> Vec<Violation> {
        syntax_error_findings(&ParsedSource::parse(Grammar::Python, source).unwrap())
    }

    #[test]
    fn valid_code_has_no_syntax_finding() {
        assert_eq!(findings("def f():\n    return 1\n"), []);
    }

    #[test]
    fn damaged_code_has_one_low_finding_at_the_first_error() {
        let reported = findings("x = 1\ndef f(:\n    return 1\ndef g(:\n    return 2\n");

        assert_eq!(reported.len(), 1);
        assert_eq!(
            (reported[0].rule, reported[0].severity),
            (Rule::SyntaxError, Severity::Low)
        );
        assert_eq!(reported[0].line, 1);
        assert!(
            reported[0]
                .message
                .starts_with("Syntax error: the parser could not read this file completely")
        );
    }
}
