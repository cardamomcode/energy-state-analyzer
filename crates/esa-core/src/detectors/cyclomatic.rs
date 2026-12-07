//! # Cyclomatic
//!
//! Reports callables whose cyclomatic complexity exceeds the configured threshold. The measure is
//! McCabe's V(G) = E − N + 2P over a reduced control-flow graph of one callable: straight-line
//! code is collapsed, and every decision replaces the current exit edges with one edge per
//! outcome. Each finding carries the decisions as hotspots for an editor heatmap.

use esa_grammars::Node;

use super::callables::{Measure, MeasuredRule, callables, finding_above};
use crate::analyze::Document;
use crate::traversal::{Step, walk};
use crate::violation::{Hotspot, Rule, Violation};

/// The complexity of a callable without any decision: one path from entry to exit.
const STRAIGHT_LINE_COMPLEXITY: i64 = 1;
/// The outcomes of a decision the adapter gives no branch count for, and of a boolean operator.
const BINARY_OUTCOMES: usize = 2;
/// The straight path a decision stands on, which its outcomes replace.
const REPLACED_PATHS: i64 = 1;
/// Every decision has at least this many outcomes.
const MINIMUM_OUTCOMES: usize = 1;

/// Whether a node is a decision: an adapter decision kind, a boolean operator, or a `try`'s else.
///
/// invariant: the complexity and the hotspots use this one predicate, so they agree on what counts.
fn is_decision(document: &Document, node: Node) -> bool {
    let language = document.language;
    language.decision_kinds.contains(&node.kind())
        || (language.boolean_operator)(node, document.parsed).is_some()
        || (language.is_try_else_clause)(node)
}

/// What one decision adds to the complexity: its outcomes minus the one path it replaces.
///
/// decision: a boolean operator always has two outcomes; any other decision has the adapter's
/// branch count, or two when the adapter gives none.
/// decision: a decision has at least one outcome. A dispatch without arms, such as Rust's
/// `match never {}`, would otherwise count none and lower the callable's complexity.
/// invariant: the result is never negative.
/// invariant: a decision with `outcomes` outcomes adds `outcomes - 1`: the complexity after it is
/// the complexity before it plus that.
fn contribution(document: &Document, node: Node) -> i64 {
    let language = document.language;
    let outcomes = if (language.boolean_operator)(node, document.parsed).is_some() {
        BINARY_OUTCOMES
    } else {
        (language.cyclomatic_branch_count)(node, document.parsed)
            .unwrap_or(BINARY_OUTCOMES)
            .max(MINIMUM_OUTCOMES)
    };
    outcomes as i64 - REPLACED_PATHS
}

/// The cyclomatic complexity of the syntax under `body`, with one hotspot per decision.
///
/// The graph is not built: inserting a decision with k outcomes before the exit adds one node and
/// k edges while keeping the graph connected (P = 1), so E − N + 2P grows by k − 1 per decision
/// from the value 1 of the single entry-to-exit edge.
///
/// invariant: a callable nested in `body` is not descended into — it is measured as its own
/// callable — though the nested callable's own node still counts if it is a decision.
/// invariant: a hotspot's weight is its contribution times one more than the number of decisions
/// enclosing it, and hotspots are in source order.
/// invariant: a decision that adds nothing, such as a `match` whose only arm catches everything,
/// has no hotspot. It still counts as enclosing the decisions inside it.
pub fn measure(document: &Document, body: Node) -> Measure {
    let language = document.language;
    let is_nested_callable =
        |node: Node| node != body && !(language.callable_views)(node, document.parsed).is_empty();
    let mut value = STRAIGHT_LINE_COMPLEXITY;
    let mut hotspots = Vec::new();
    let mut depth: i64 = 0;

    let mut steps = walk(body);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) => {
                let decision = is_decision(document, node);
                if decision {
                    let added = contribution(document, node);
                    value += added;
                    hotspots.extend((added > 0).then(|| Hotspot {
                        line: document.parsed.start_of(node).line,
                        weight: added * (1 + depth),
                    }));
                }
                if is_nested_callable(node) {
                    steps.skip_children();
                } else if decision {
                    depth += 1;
                }
            }
            Step::Leave(node) if is_decision(document, node) && !is_nested_callable(node) => {
                depth -= 1
            }
            Step::Leave(_) => {}
        }
    }
    Measure { value, hotspots }
}

/// Report every callable whose cyclomatic complexity exceeds the medium threshold.
pub fn cyclomatic(document: &Document) -> Vec<Violation> {
    let rule = MeasuredRule {
        rule: Rule::Complexity,
        thresholds: document.options.cyclomatic,
        message: |complexity| {
            format!(
                "High cyclomatic complexity: {complexity}. Consider breaking down this function."
            )
        },
    };
    callables(document)
        .into_iter()
        .filter_map(|callable| {
            finding_above(
                document,
                &rule,
                callable.anchor,
                measure(document, callable.body),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{Reported, python_findings};
    use crate::options::{Options, Thresholds};
    use crate::violation::Severity;

    fn every_callable() -> Options {
        Options {
            cyclomatic: Thresholds { medium: 0, high: 3 },
            ..Options::default()
        }
    }

    fn reported(source: &str) -> Vec<Reported> {
        python_findings(cyclomatic, source, &every_callable())
    }

    fn complexities(source: &str) -> Vec<i64> {
        reported(source).iter().map(Reported::number).collect()
    }

    #[test]
    fn straight_line_code_has_complexity_one() {
        assert_eq!(complexities("def f():\n    return 1\n"), [1]);
    }

    #[test]
    fn each_decision_and_each_boolean_operator_adds_one() {
        let source = "def f(a, b, c):\n    if a and b or c:\n        pass\n    elif a:\n        pass\n    for x in a:\n        pass\n    return 1 if a else 2\n";
        assert_eq!(complexities(source), [7]);
    }

    #[test]
    fn a_match_adds_its_cases_and_an_unmatched_path_only_without_a_fallback() {
        let open = "def f(x):\n    match x:\n        case 1:\n            pass\n        case 2:\n            pass\n";
        let closed = format!("{open}        case _:\n            pass\n");

        assert_eq!(complexities(open), [3]);
        assert_eq!(complexities(&closed), [3]);
    }

    #[test]
    fn only_the_else_of_a_try_is_a_decision() {
        let source = "def f(a):\n    try:\n        pass\n    except E:\n        pass\n    else:\n        pass\n    while a:\n        pass\n    else:\n        pass\n";
        assert_eq!(complexities(source), [4]);
    }

    #[test]
    fn a_nested_callable_is_measured_on_its_own_and_reported_after_its_parent() {
        let source = "def outer(a):\n    if a:\n        pass\n    def inner(b):\n        if b:\n            pass\n        if b:\n            pass\n";
        let found = reported(source);

        assert_eq!(
            found
                .iter()
                .map(|f| (f.line, f.number()))
                .collect::<Vec<_>>(),
            [(0, 2), (3, 3)]
        );
    }

    #[test]
    fn the_lambda_keyword_token_is_not_a_second_callable() {
        // The grammar gives the `lambda` keyword the same kind as the lambda expression.
        let found = reported("g = lambda c: c if c else 0\n");

        assert_eq!(
            found
                .iter()
                .map(|f| (f.line, f.column, f.number()))
                .collect::<Vec<_>>(),
            [(0, 4, 2)]
        );
    }

    #[test]
    fn hotspots_weigh_each_decision_by_the_decisions_enclosing_it() {
        let source = "def f(a, b):\n    if a:\n        while b:\n            pass\n    if b:\n        pass\n";
        let found = reported(source);

        assert_eq!(found[0].hotspots, [(1, 1), (2, 2), (4, 1)]);
    }

    #[test]
    fn a_decision_that_adds_nothing_has_no_hotspot() {
        let source = "def f(a, b):\n    match a:\n        case _:\n            if b:\n                pass\n    if b:\n        pass\n";
        let found = reported(source);

        assert_eq!(found[0].hotspots, [(3, 2), (5, 1)]);
    }

    #[test]
    fn severity_escalates_past_the_high_threshold() {
        let source = "def f(a):\n    if a:\n        pass\n    if a:\n        pass\n    if a:\n        pass\n";
        let found = reported(source);

        assert_eq!((found[0].number(), found[0].severity), (4, Severity::High));
        assert_eq!((found[0].line, found[0].column), (0, 0));
    }

    #[test]
    fn nothing_is_reported_at_the_default_threshold_for_ten_paths() {
        let body: String = (0..9).map(|_| "    if a:\n        pass\n").collect();
        let source = format!("def f(a):\n{body}");

        assert_eq!(
            python_findings(cyclomatic, &source, &Options::default()),
            []
        );
        assert_eq!(complexities(&source), [10]);
    }
}
