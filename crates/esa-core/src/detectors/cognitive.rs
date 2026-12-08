//! # Cognitive
//!
//! Reports callables whose cognitive complexity exceeds the configured threshold. The measure is
//! an independent, syntax-based implementation modeled on SonarSource's Cognitive Complexity:
//! breaks in linear flow add one, structures add their nesting level on top, and a run of the same
//! boolean operator adds one. Recursion cycles are not detected.

use esa_grammars::Node;

use super::callables::{Measure, MeasuredRule, callables, finding_above};
use crate::analyze::Document;
use crate::languages::{BooleanOperator, CallableView, CognitiveIncrement, CognitiveStructure};
use crate::traversal::{children, named_children};
use crate::violation::{Hotspot, Rule, Violation};

/// One part of a boolean expression in source order, with parentheses removed.
enum BooleanPart<'tree> {
    /// An operator, located at its token so a multi-line condition gets accurate heatmap lines.
    Operator(Node<'tree>, BooleanOperator),
    Operand(Node<'tree>),
}

/// The operator token between two operands, or the whole expression when no child lies between.
fn operator_anchor<'tree>(node: Node<'tree>, left: Node, right: Node) -> Node<'tree> {
    children(node)
        .into_iter()
        .find(|child| {
            child.start_byte() >= left.end_byte() && child.end_byte() <= right.start_byte()
        })
        .unwrap_or(node)
}

/// One step of flattening a boolean expression: a node still to read, or a part already read
/// that waits for its place in source order.
enum Pending<'tree> {
    Expand(Node<'tree>),
    Emit(BooleanPart<'tree>),
}

/// Read one node of a boolean expression. An operator schedules its operands around itself,
/// parentheses schedule what they hold, and any other node is an operand, which is returned.
///
/// invariant: what is scheduled is pushed last to first, so it is read in source order.
fn expand<'tree>(
    document: &Document,
    node: Node<'tree>,
    pending: &mut Vec<Pending<'tree>>,
) -> Option<BooleanPart<'tree>> {
    let language = document.language;
    if let Some(operator) = (language.boolean_operator)(node, document.parsed) {
        let operands = named_children(node);
        match (operands.first(), operands.last()) {
            (Some(&left), Some(&right)) if left != right => {
                let anchor = operator_anchor(node, left, right);
                pending.push(Pending::Expand(right));
                pending.push(Pending::Emit(BooleanPart::Operator(anchor, operator)));
                pending.push(Pending::Expand(left));
            }
            _ => pending.extend(
                operands
                    .into_iter()
                    .rev()
                    .map(|operand| Pending::Emit(BooleanPart::Operand(operand))),
            ),
        }
        return None;
    }
    match (language.cognitive_structure)(node, document.parsed) {
        Some(CognitiveStructure::BooleanGroup(inner)) => {
            pending.push(Pending::Expand(inner));
            None
        }
        _ => Some(BooleanPart::Operand(node)),
    }
}

/// Flatten a boolean expression into operators and operands in source order.
///
/// decision: parentheses around one expression continue the sequence; a negation or any other
/// expression is an operand, so a boolean sequence inside it is scored on its own.
/// invariant: an operator with fewer than two distinct named operands contributes no operator
/// part; its named children become operands.
fn boolean_parts<'tree>(document: &Document, expression: Node<'tree>) -> Vec<BooleanPart<'tree>> {
    let mut parts = Vec::new();
    let mut pending = vec![Pending::Expand(expression)];
    while let Some(next) = pending.pop() {
        let part = match next {
            Pending::Emit(part) => Some(part),
            Pending::Expand(node) => expand(document, node, &mut pending),
        };
        parts.extend(part);
    }
    parts
}

/// One step of a walk.
enum Work<'tree> {
    /// Score this node at this nesting level.
    Visit(Node<'tree>, usize),
    /// Record this many points at this node.
    Add(Node<'tree>, usize),
}

/// The steps a boolean expression stands for, in source order: one point at each operator that
/// differs from the operator before it, and a visit of each operand.
///
/// invariant: only a change of operator scores, so `a and b and c` adds one and `a and b or c`
/// adds two; operands are visited at the expression's own nesting level.
fn boolean_steps<'tree>(
    document: &Document,
    expression: Node<'tree>,
    nesting: usize,
) -> Vec<Work<'tree>> {
    let mut previous = None;
    boolean_parts(document, expression)
        .into_iter()
        .filter_map(|part| match part {
            BooleanPart::Operand(operand) => Some(Work::Visit(operand, nesting)),
            BooleanPart::Operator(anchor, operator) => {
                let changed = previous.replace(operator) != Some(operator);
                changed.then_some(Work::Add(anchor, 1))
            }
        })
        .collect()
}

/// The steps any other node stands for: its own points when it is a control-flow structure, then
/// a visit of each child, one level deeper for a structure's bodies and for everything inside a
/// callable.
fn structure_steps<'tree>(
    document: &Document,
    node: Node<'tree>,
    nesting: usize,
) -> Vec<Work<'tree>> {
    let structure = (document.language.cognitive_structure)(node, document.parsed);
    let (points, bodies) = match structure {
        Some(CognitiveStructure::Flow(CognitiveIncrement::Structural, bodies)) => {
            (Some(1 + nesting), bodies)
        }
        Some(CognitiveStructure::Flow(
            CognitiveIncrement::Hybrid | CognitiveIncrement::Fundamental,
            bodies,
        )) => (Some(1), bodies),
        Some(CognitiveStructure::Closure) => (None, children(node)),
        _ if (document.language.is_function_definition)(node) => (None, children(node)),
        _ => (None, Vec::new()),
    };
    let visits = children(node)
        .into_iter()
        .map(|child| Work::Visit(child, nesting + usize::from(bodies.contains(&child))));
    points
        .map(|points| Work::Add(node, points))
        .into_iter()
        .chain(visits)
        .collect()
}

/// The cognitive complexity of a callable, with one hotspot per scoring node.
///
/// decision: the callable's own declaration is not scored — it is the thing being measured — so
/// its body starts at nesting 0.
/// decision: the score is the sum of the hotspot weights from one walk, so the heatmap and the
/// reported number cannot disagree about which syntax counts.
/// invariant: hotspots are in source order, where a control structure precedes its contents and
/// a boolean operator sits between its operands.
pub fn measure(document: &Document, callable: &CallableView) -> Measure {
    let roots: Vec<Node> = callable
        .bodies()
        .flat_map(|body| {
            if callable.anchor == body {
                children(body)
            } else {
                vec![body]
            }
        })
        .collect();
    // The steps still to take, the next one last.
    let mut work: Vec<Work> = roots
        .into_iter()
        .rev()
        .map(|root| Work::Visit(root, 0))
        .collect();
    let mut hotspots = Vec::new();

    while let Some(step) = work.pop() {
        match step {
            Work::Add(node, points) => {
                hotspots.push(Hotspot {
                    line: document.parsed.start_of(node).line,
                    weight: points as i64,
                });
            }
            Work::Visit(node, nesting) => {
                let steps = if (document.language.boolean_operator)(node, document.parsed).is_some()
                {
                    boolean_steps(document, node, nesting)
                } else {
                    structure_steps(document, node, nesting)
                };
                work.extend(steps.into_iter().rev());
            }
        }
    }

    Measure {
        value: hotspots.iter().map(|hotspot| hotspot.weight).sum(),
        hotspots,
    }
}

/// Report every callable whose cognitive complexity exceeds the medium threshold.
pub fn cognitive(document: &Document) -> Vec<Violation> {
    let rule = MeasuredRule {
        rule: Rule::Cognitive,
        thresholds: document.options.cognitive,
        message: |complexity, _| {
            format!(
                "High cognitive complexity: {complexity}. This function is hard to read; consider extracting its most deeply nested block into a named function, then flattening what remains."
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
                measure(document, &callable),
            )
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{Reported, python_findings};
    use crate::options::{Options, Thresholds};
    use crate::violation::Severity;

    fn reported(source: &str) -> Vec<Reported> {
        let every_scoring_callable = Options {
            cognitive: Thresholds { medium: 0, high: 3 },
            ..Options::default()
        };
        python_findings(cognitive, source, &every_scoring_callable)
    }

    fn scores(source: &str) -> Vec<i64> {
        reported(source).iter().map(Reported::number).collect()
    }

    #[test]
    fn a_callable_that_scores_nothing_is_not_reported() {
        assert!(scores("def f():\n    return 1\n").is_empty());
    }

    #[test]
    fn a_structure_adds_one_plus_its_nesting_level() {
        let source = "def f(a):\n    if a:\n        for x in a:\n            while x:\n                pass\n";
        let found = reported(source);

        assert_eq!(found[0].number(), 6);
        assert_eq!(found[0].hotspots, [(1, 1), (2, 2), (3, 3)]);
    }

    #[test]
    fn elif_and_else_add_one_each_without_a_nesting_level() {
        let source = "def f(a):\n    if a:\n        if a:\n            pass\n        elif a:\n            pass\n        else:\n            pass\n";
        let found = reported(source);

        assert_eq!(found[0].hotspots, [(1, 1), (2, 2), (4, 1), (6, 1)]);
    }

    #[test]
    fn the_else_of_a_loop_scores_and_the_else_of_a_try_does_not() {
        let source = "def f(a):\n    try:\n        pass\n    except E:\n        pass\n    else:\n        pass\n    for x in a:\n        pass\n    else:\n        pass\n";
        assert_eq!(reported(source)[0].hotspots, [(3, 1), (7, 1), (9, 1)]);
    }

    #[test]
    fn a_run_of_one_boolean_operator_adds_one_and_each_change_adds_another() {
        assert_eq!(scores("def f(a, b, c):\n    return a and b and c\n"), [1]);
        assert_eq!(scores("def f(a, b, c):\n    return a and b or c\n"), [2]);
        assert_eq!(scores("def f(a, b, c):\n    return a and (b and c)\n"), [1]);
        assert_eq!(
            scores("def f(a, b, c):\n    return a and not (b and c)\n"),
            [2]
        );
    }

    #[test]
    fn a_boolean_operator_is_located_on_its_own_line() {
        let source = "def f(a, b, c):\n    return (a\n        and b\n        or c)\n";
        assert_eq!(reported(source)[0].hotspots, [(2, 1), (3, 1)]);
    }

    #[test]
    fn a_nested_callable_raises_nesting_for_its_parent_and_is_also_reported_itself() {
        let source = "def outer(a):\n    def inner(b):\n        if b:\n            pass\n    g = lambda c: c if c else 0\n";
        let found = reported(source);

        assert_eq!(
            found
                .iter()
                .map(|f| (f.line, f.number()))
                .collect::<Vec<_>>(),
            [(0, 4), (1, 1), (4, 1)]
        );
    }

    #[test]
    fn a_conditional_expression_nests_its_branches_only() {
        let source = "def f(a, b):\n    return (1 if b else 2) if (3 if a else 4) else 5\n";
        assert_eq!(scores(source), [4]);
    }

    #[test]
    fn a_score_over_the_medium_bar_is_medium_and_over_the_high_bar_is_high() {
        let options = Options {
            cognitive: Thresholds { medium: 1, high: 3 },
            ..Options::default()
        };
        let severity_of = |source: &str| {
            python_findings(cognitive, source, &options)
                .first()
                .map(|finding| finding.severity)
        };

        // One point is at the medium bar, not over it.
        assert_eq!(severity_of("def f(a):\n    if a:\n        pass\n"), None);
        // Two points are over it.
        assert_eq!(
            severity_of("def f(a):\n    if a:\n        pass\n    else:\n        pass\n"),
            Some(Severity::Medium)
        );
        // Three points are at the high bar, not over it.
        assert_eq!(
            severity_of("def f(a, b):\n    if a:\n        if b:\n            pass\n"),
            Some(Severity::Medium)
        );
        // Four points are over it.
        assert_eq!(
            severity_of(
                "def f(a, b):\n    if a:\n        if b:\n            pass\n    if b:\n        pass\n"
            ),
            Some(Severity::High)
        );
    }
}
