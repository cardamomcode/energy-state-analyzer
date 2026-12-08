//! # Match opportunity
//!
//! Reports an if/else-if chain whose every branch compares the same variable with a literal: a
//! dispatch that a match or switch statement would state directly and check for exhaustiveness.

use std::collections::HashSet;

use esa_grammars::Node;

use crate::analyze::Document;
use crate::languages::{ComparisonPolarity, EqualityComparison, LanguageAdapter};
use crate::traversal::{Step, children, has_kind, walk};
use crate::violation::{Rule, Severity, Violation};

fn child_of_kind<'tree>(node: Node<'tree>, kind: Option<&str>) -> Option<Node<'tree>> {
    children(node)
        .into_iter()
        .find(|child| has_kind(*child, kind))
}

/// The conditional nested as the alternative of `conditional`: inside its else clause, or as a
/// direct child in a grammar without else-clause nodes.
fn nested_alternative<'tree>(
    language: &LanguageAdapter,
    conditional: Node<'tree>,
) -> Option<Node<'tree>> {
    let kinds = &language.kinds;
    match kinds.else_clause {
        Some(_) => child_of_kind(conditional, kinds.else_clause)
            .and_then(|else_clause| child_of_kind(else_clause, kinds.if_statement)),
        None => child_of_kind(conditional, kinds.if_statement),
    }
}

/// A conditional and its else-if branches in source order.
///
/// decision: the adapter's flat branch list is used where the grammar has branch nodes; otherwise
/// the chain is followed through nested else/if shapes until it ends.
fn chain_branches<'tree>(language: &LanguageAdapter, conditional: Node<'tree>) -> Vec<Node<'tree>> {
    let flat = (language.else_if_branches)(conditional);
    if !flat.is_empty() {
        return std::iter::once(conditional).chain(flat).collect();
    }
    std::iter::successors(Some(conditional), |current| {
        nested_alternative(language, *current)
    })
    .collect()
}

/// The variable an equality compares with a literal, whichever side it is on.
///
/// decision: only equality counts as dispatch; `x != "a"` excludes one value instead of selecting
/// a branch.
fn compared_variable<'tree>(
    document: &Document,
    comparison: &EqualityComparison<'tree>,
) -> Option<Node<'tree>> {
    let language = document.language;
    let is_variable = |node: Node| language.variable_reference_kinds.contains(&node.kind());
    let (left, right) = (comparison.left, comparison.right);
    match comparison.polarity {
        ComparisonPolarity::NotEqual => None,
        ComparisonPolarity::Equal
            if is_variable(left) && (language.is_match_case_literal)(right, document.parsed) =>
        {
            Some(left)
        }
        ComparisonPolarity::Equal
            if is_variable(right) && (language.is_match_case_literal)(left, document.parsed) =>
        {
            Some(right)
        }
        ComparisonPolarity::Equal => None,
    }
}

/// The names of the variables this one node compares with literals: by equality first, then by
/// membership.
fn compared_names(document: &Document, node: Node) -> Vec<String> {
    let language = document.language;
    let equalities = (language.equality_comparisons)(node, document.parsed);
    let memberships = (language.membership_comparisons)(node, document.parsed);
    let by_equality = equalities
        .iter()
        .filter_map(|comparison| compared_variable(document, comparison));
    let by_membership = memberships
        .iter()
        .map(|comparison| comparison.left)
        .filter(|left| language.variable_reference_kinds.contains(&left.kind()));
    by_equality
        .chain(by_membership)
        .map(|variable| document.parsed.text_of(variable))
        .collect()
}

/// The names of the variables one branch's condition compares with a literal, in source order.
///
/// invariant: other branches of the chain, blocks, and else clauses are not entered, so a
/// comparison in a branch body can never supply the discriminant.
fn discriminants(document: &Document, branch: Node, chain: &[Node]) -> Vec<String> {
    let kinds = &document.language.kinds;
    let pruned = |node: Node| {
        (node != branch && chain.contains(&node))
            || has_kind(node, kinds.block)
            || has_kind(node, kinds.else_clause)
    };

    let mut names = Vec::new();
    let mut steps = walk(branch);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) if pruned(node) => steps.skip_children(),
            Step::Enter(node) => names.extend(compared_names(document, node)),
            Step::Leave(_) => {}
        }
    }
    names
}

/// The first variable of the first branch that every other branch also compares; `None` when a
/// branch compares no variable at all or no variable is shared.
fn common_discriminant(per_branch: &[Vec<String>]) -> Option<&String> {
    let (first, rest) = per_branch.split_first()?;
    if per_branch.iter().any(Vec::is_empty) {
        return None;
    }
    first
        .iter()
        .find(|variable| rest.iter().all(|names| names.contains(variable)))
}

/// The finding for a chain that starts at `first`, when it has at least the configured number
/// of branches and they all compare one variable with literals.
fn chain_finding(document: &Document, first: Node, chain: &[Node]) -> Option<Violation> {
    if (chain.len() as i64) < document.options.match_min_branches {
        return None;
    }
    let per_branch: Vec<Vec<String>> = chain
        .iter()
        .map(|branch| discriminants(document, *branch, chain))
        .collect();
    let variable = common_discriminant(&per_branch)?;
    let start = document.parsed.start_of(first);
    Some(Violation {
        line: start.line,
        column: start.column,
        rule: Rule::MatchOpportunity,
        severity: Severity::Low,
        message: format!(
            "This {}-way {} chain all branch on '{variable}'. Consider {} for clearer, exhaustiveness-checked dispatch.",
            chain.len(),
            document.language.branch_chain_name,
            document.language.dispatch_advice
        ),
        hotspots: Vec::new(),
        measure: None,
    })
}

/// Report every if/else-if chain with at least the configured number of branches that all compare
/// one variable with literals, at the chain's first conditional and at low severity.
///
/// invariant: a conditional that is a later branch of a chain already seen is not the start of a
/// chain of its own, so a chain is reported once.
pub fn match_opportunity(document: &Document) -> Vec<Violation> {
    let language = document.language;
    let mut later_branches: HashSet<usize> = HashSet::new();
    let mut findings = Vec::new();

    for step in walk(document.parsed.tree().root_node()) {
        let Step::Enter(node) = step else { continue };
        if !has_kind(node, language.kinds.if_statement) || later_branches.contains(&node.id()) {
            continue;
        }
        let chain = chain_branches(language, node);
        later_branches.extend(chain.iter().skip(1).map(Node::id));
        findings.extend(chain_finding(document, node, &chain));
    }
    findings
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::python_findings;
    use crate::options::Options;

    /// The findings as `(line, branches, variable)`.
    fn reported(source: &str) -> Vec<(usize, i64, String)> {
        python_findings(match_opportunity, source, &Options::default())
            .into_iter()
            .map(|finding| {
                (
                    finding.line,
                    finding.stated_count(),
                    finding.message.split('\'').nth(1).unwrap().to_owned(),
                )
            })
            .collect()
    }

    fn chain(conditions: &[&str]) -> String {
        let mut source = String::from("def f(x, y):\n");
        for (index, condition) in conditions.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { "elif" };
            source.push_str(&format!("    {keyword} {condition}:\n        pass\n"));
        }
        source
    }

    #[test]
    fn the_message_names_the_chain_and_the_dispatch_as_the_language_spells_them() {
        use crate::detectors::test_support::{kotlin_findings, rust_findings};

        let rust = "fn f(x: i32) -> i32 { if x == 1 { 1 } else if x == 2 { 2 } else if x == 3 { 3 } else { 4 } }";
        let kotlin = "fun f(x: Int): Int {\n    if (x == 1) { return 1 } else if (x == 2) { return 2 } else if (x == 3) { return 3 }\n    return 4\n}\n";
        assert_eq!(
            rust_findings(match_opportunity, rust, &Options::default())[0].message,
            "This 3-way if/else if chain all branch on 'x'. Consider a match expression for clearer, exhaustiveness-checked dispatch."
        );
        assert_eq!(
            kotlin_findings(match_opportunity, kotlin, &Options::default())[0].message,
            "This 3-way if/else if chain all branch on 'x'. Consider a when expression for clearer, exhaustiveness-checked dispatch."
        );
    }

    #[test]
    fn three_branches_on_one_variable_are_reported_at_the_if() {
        let source = chain(&["x == 1", "x == 2", "x == 3"]);
        let found = python_findings(match_opportunity, &source, &Options::default());

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 4, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "This 3-way if/elif chain all branch on 'x'. Consider a match statement for clearer, exhaustiveness-checked dispatch."
        );
    }

    #[test]
    fn two_branches_are_too_few() {
        assert!(reported(&chain(&["x == 1", "x == 2"])).is_empty());
    }

    #[test]
    fn membership_reversed_operands_and_attributes_count() {
        let source = chain(&[
            "x.kind == \"a\"",
            "\"b\" == x.kind",
            "x.kind in (\"c\", \"d\")",
        ]);
        assert_eq!(reported(&source), [(1, 3, "x.kind".to_owned())]);
    }

    #[test]
    fn inequality_a_non_literal_or_a_different_variable_breaks_the_chain() {
        assert!(reported(&chain(&["x == 1", "x != 2", "x == 3"])).is_empty());
        assert!(reported(&chain(&["x == 1", "x == y", "x == 3"])).is_empty());
        assert!(reported(&chain(&["x == 1", "y == 2", "x == 3"])).is_empty());
    }

    #[test]
    fn a_comparison_in_a_branch_body_does_not_supply_the_variable() {
        let source = "def f(x, y):\n    if x == 1:\n        pass\n    elif y:\n        z = x == 2\n    elif x == 3:\n        pass\n";
        assert!(reported(source).is_empty());
    }

    #[test]
    fn the_first_shared_variable_of_the_first_branch_is_named() {
        let source = chain(&["y == 0 and x == 1", "x == 2 and y == 0", "x == 3 or y == 1"]);
        assert_eq!(reported(&source), [(1, 3, "y".to_owned())]);
    }

    #[test]
    fn the_branch_threshold_comes_from_the_options() {
        let options = Options {
            match_min_branches: 2,
            ..Options::default()
        };
        assert_eq!(
            python_findings(match_opportunity, &chain(&["x == 1", "x == 2"]), &options).len(),
            1
        );
    }
}
