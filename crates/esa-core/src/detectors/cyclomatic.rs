//! # Cyclomatic
//!
//! Reports callables whose cyclomatic complexity exceeds the configured threshold. The measure is
//! McCabe's V(G) = E − N + 2P over a reduced control-flow graph of one callable: straight-line
//! code is collapsed, and every decision replaces the current exit edges with one edge per
//! outcome. Each finding carries the decisions as hotspots for an editor heatmap.

use esa_grammars::{Node, NodeKind};

use super::callables::{Measure, MeasuredRule, callables, finding_above, has_callable_view};
use crate::analyze::Document;
use crate::languages::dispatch_syntax::{Arm, Dispatch};
use crate::languages::{CallableView, CognitiveStructure};
use crate::traversal::{Step, named_children, walk};
use crate::violation::{Hotspot, Rule, Violation};

/// The complexity of a callable without any decision: one path from entry to exit.
const STRAIGHT_LINE_COMPLEXITY: i64 = 1;
/// The outcomes of a decision that is not a multi-way one, and of a boolean operator.
const BINARY_OUTCOMES: usize = 2;
/// The straight path a decision stands on, which its outcomes replace.
const REPLACED_PATHS: i64 = 1;
/// Every decision has at least this many outcomes.
const MINIMUM_OUTCOMES: usize = 1;
/// The advice is about the working arms of a dispatch when at least one in this many of the
/// callable's paths is in them.
const DOMINANT_SHARE: i64 = 2;
/// A flat arm has at most this many steps.
const MOST_FLAT_STEPS: usize = 1;

/// Whether a node is a decision: an adapter decision kind, a boolean operator, or a `try`'s else.
///
/// invariant: the complexity and the hotspots use this one predicate, so they agree on what counts.
fn is_decision(document: &Document, node: Node) -> bool {
    let language = document.language;
    language.decision_kinds.contains(&node.kind_name())
        || (language.boolean_operator)(node, document.parsed).is_some()
        || (language.is_try_else_clause)(node)
}

/// Whether a node keeps an arm from being flat: a decision, an anonymous function, a binding
/// or sequence, or a block of several steps anywhere inside the arm's one step.
fn is_work(document: &Document, node: Node) -> bool {
    let language = document.language;
    let syntax = &language.arm_syntax;
    is_decision(document, node)
        || syntax.steps.contains(&node.kind_name())
        || (language.cognitive_structure)(node, document.parsed)
            == Some(CognitiveStructure::Closure)
        || has_callable_view(document, node)
        || (syntax.wrappers.contains(&node.kind_name())
            && syntax.unwrapped(named_children(node)).len() > MOST_FLAT_STEPS)
}

/// Whether an arm is flat: it names its case and hands over. The pattern alone selects it, and
/// its body is at most one step with no work inside.
///
/// decision: calls, constructions, operators, and pipelines are allowed in the one step. What
/// is not allowed is what makes an arm worth a test of its own: a guard, a decision, several
/// steps, or an anonymous function.
/// decision: a block of several steps is not flat even when it holds no decision. Extracting it
/// gives the steps a name and makes them a unit that can be tested by itself.
/// invariant: line breaks do not matter. An expression is one step however it is formatted.
/// invariant: an arm without a body is flat. A `case` label that falls through to the next
/// shares that one's body.
pub fn is_flat(document: &Document, arm: &Arm) -> bool {
    let steps = document.language.arm_syntax.unwrapped(arm.body.clone());
    !arm.guarded
        && steps.len() <= MOST_FLAT_STEPS
        && !steps.iter().any(|step| {
            walk(*step).any(|visit| matches!(visit, Step::Enter(node) if is_work(document, node)))
        })
}

/// The outcomes of a multi-way decision.
///
/// A dispatch whose arms each name a case and hand over is a table written as syntax. A reader
/// checks it at a glance, and where the language requires the arms to be exhaustive the compiler
/// checks that no case is forgotten.
///
/// decision: all the flat arms are one outcome together, "look the case up". Every other arm
/// is an outcome of its own, and so is the unmatched path. McCabe's own paper allowed a large
/// `case` statement to exceed his limit; this counts the arms that do work and not the table.
/// tradeoff: one outcome per arm scores a 30-entry dispatcher like 30 nested decisions, and the
/// ways to lower that score make the code worse: a map loses the exhaustiveness check, and
/// splitting the table scatters it. With this count, moving an arm's work into a named
/// function lowers the score, which is the change the finding should ask for.
/// invariant: a flat arm holds no decision, so merging the flat arms never hides one.
/// invariant: a dispatch without a flat arm counts one outcome per arm, as McCabe counts it.
fn dispatch_outcomes(document: &Document, dispatch: &Dispatch) -> usize {
    let working = working_arms(document, dispatch);
    let flat = dispatch.arms.len() - working;
    usize::from(flat > 0) + working + usize::from(dispatch.has_unmatched_path)
}

/// The number of arms of a dispatch that are not flat.
fn working_arms(document: &Document, dispatch: &Dispatch) -> usize {
    dispatch
        .arms
        .iter()
        .filter(|arm| !is_flat(document, arm))
        .count()
}

/// The paths of a callable that are in working arms of its dispatches, for the advice of its
/// finding: one for each working arm, and what the decisions inside that arm add.
///
/// decision: the paths inside the arms count, and not only the arms. One arm of two hundred
/// lines holds most of a function's paths and is the first thing to extract.
/// decision: a dispatch whose arms are all guarded is left out. A Kotlin `when` without a
/// subject and an Erlang `if` are chains of conditions, and "keep the dispatch and extract the
/// arms" is not the advice for a chain.
/// invariant: a dispatch is not descended into, so a dispatch nested in an arm is counted once,
/// as part of that arm. A callable nested in `body` is not descended into either.
fn paths_in_working_arms(document: &Document, body: Node) -> i64 {
    let language = document.language;
    let mut total = 0;
    let mut steps = walk(body);
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if node != body && has_callable_view(document, node) {
            steps.skip_children();
            continue;
        }
        let dispatch = (language.dispatch)(node, document.parsed)
            .filter(|dispatch| dispatch.arms.iter().any(|arm| !arm.guarded));
        if let Some(dispatch) = dispatch {
            total += dispatch
                .arms
                .iter()
                .filter(|arm| !is_flat(document, arm))
                .map(|arm| REPLACED_PATHS + paths_added_in(document, arm))
                .sum::<i64>();
            steps.skip_children();
        }
    }
    total
}

/// What the decisions in the body of an arm add to the complexity.
fn paths_added_in(document: &Document, arm: &Arm) -> i64 {
    arm.body
        .iter()
        .map(|part| measure(document, *part).value - STRAIGHT_LINE_COMPLEXITY)
        .sum()
}

/// The paths of one callable: all of them, and those in working arms of its dispatches.
struct Paths {
    complexity: i64,
    in_working_arms: i64,
}

/// The message of a finding: the complexity, and what to do about it.
///
/// decision: when at least half of the paths are in arms of a dispatch that do their own work,
/// the advice names them and says to keep the dispatch. "Break down this function" alone
/// invites replacing the `match` with a map or splitting it, which removes the paths from the
/// count and makes the code worse. Moving each arm's work into a named function is the change
/// that both lowers the count and gives the work a name and a test.
fn message(document: &Document, paths: Paths) -> String {
    let Paths {
        complexity,
        in_working_arms: paths_in_arms,
    } = paths;
    if paths_in_arms * DOMINANT_SHARE < complexity {
        return format!(
            "High cyclomatic complexity: {complexity}. Consider extracting each coherent decision into a named function, so that no one function has many independent paths."
        );
    }
    format!(
        "High cyclomatic complexity: {complexity}. {paths_in_arms} of its paths are in branches of {} that do their own work. Keep the dispatch: move the work of each such branch into a named function, so that the branch only names its case and hands over.",
        document.language.dispatch_advice
    )
}

/// What one decision adds to the complexity: its outcomes minus the one path it replaces.
///
/// decision: a boolean operator always has two outcomes; a multi-way decision has the outcomes
/// of its arms; any other decision has two.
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
        (language.dispatch)(node, document.parsed)
            .map_or(BINARY_OUTCOMES, |dispatch| {
                dispatch_outcomes(document, &dispatch)
            })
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
    let is_nested_callable = |node: Node| node != body && has_callable_view(document, node);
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

/// The cyclomatic complexity of a function: that of each of its clauses, where the clauses share
/// the one entry-to-exit path that a body starts from.
fn measure_function(document: &Document, callable: &CallableView) -> Measure {
    let clauses: Vec<Measure> = callable
        .bodies()
        .map(|body| measure(document, body))
        .collect();
    let shared_paths = (clauses.len() as i64 - 1) * STRAIGHT_LINE_COMPLEXITY;
    Measure {
        value: clauses.iter().map(|clause| clause.value).sum::<i64>() - shared_paths,
        hotspots: clauses
            .into_iter()
            .flat_map(|clause| clause.hotspots)
            .collect(),
    }
}

/// Report every callable whose cyclomatic complexity exceeds the medium threshold.
pub fn cyclomatic(document: &Document) -> Vec<Violation> {
    let rule = MeasuredRule {
        rule: Rule::Complexity,
        thresholds: document.options.cyclomatic,
        message: |complexity, _| {
            format!(
                "High cyclomatic complexity: {complexity}. Consider extracting each coherent decision into a named function, so that no one function has many independent paths."
            )
        },
    };
    callables(document)
        .into_iter()
        .filter_map(|callable| {
            let measured = measure_function(document, &callable);
            let complexity = measured.value;
            let found = finding_above(document, &rule, callable.anchor, measured)?;
            Some(Violation {
                message: message(
                    document,
                    Paths {
                        complexity,
                        in_working_arms: callable
                            .bodies()
                            .map(|body| paths_in_working_arms(document, body))
                            .sum(),
                    },
                ),
                ..found
            })
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        Reported, cpp_findings, csharp_findings, erlang_findings, fsharp_findings, kotlin_findings,
        python_findings, rust_findings, typescript_findings,
    };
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

    /// One language's findings of a detector for a source.
    type Findings = fn(fn(&Document) -> Vec<Violation>, &str, &Options) -> Vec<Reported>;

    /// The complexity of the first callable a language's findings report.
    fn first_complexity(findings: Findings, source: &str) -> i64 {
        findings(cyclomatic, source, &every_callable())[0].number()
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
    fn arms_that_do_work_are_an_outcome_each_and_an_unmatched_path_one_more() {
        let open = "def f(x):\n    match x:\n        case 1:\n            a = g()\n            h(a)\n        case 2:\n            a = h()\n            g(a)\n";
        let closed = format!("{open}        case _:\n            a = g()\n            g(a)\n");

        assert_eq!(complexities(open), [3]);
        assert_eq!(complexities(&closed), [3]);
    }

    #[test]
    fn flat_arms_are_one_outcome_together() {
        let table = "def f(x):\n    match x:\n        case 1:\n            return 'a'\n        case 2:\n            return g(x, 1)\n        case 3:\n            return P(h(x)).name\n        case _:\n            return None\n";
        let open = "def f(x):\n    match x:\n        case 1:\n            return 'a'\n        case 2:\n            return 'b'\n";

        assert_eq!(complexities(table), [1]);
        assert_eq!(complexities(open), [2]);
    }

    #[test]
    fn a_guard_a_decision_a_lambda_or_a_second_step_keeps_an_arm_from_being_flat() {
        let arm = |body: &str| {
            format!(
                "def f(x):\n    match x:\n        case 1:\n            return 'a'\n        case 2:\n            return 'b'\n        {body}\n        case _:\n            return None\n"
            )
        };

        assert_eq!(complexities(&arm("case 3:\n            return 'c'")), [1]);
        assert_eq!(
            complexities(&arm("case 3 if x:\n            return 'c'")),
            [2]
        );
        // The conditional expression is a decision of its own, on top of the arm.
        assert_eq!(
            complexities(&arm("case 3:\n            return 'c' if x else 'd'")),
            [3]
        );
        assert_eq!(
            complexities(&arm("case 3:\n            return map(lambda y: y, x)"))[0],
            2
        );
        assert_eq!(
            complexities(&arm("case 3:\n            log(x)\n            return 'c'")),
            [2]
        );
    }

    #[test]
    fn formatting_and_wrappers_do_not_change_whether_an_arm_is_flat() {
        let one_line = "fn f(x: K) -> u8 { match x { K::A => g(1, 2), K::B => 2, K::C => 3 } }";
        let wrapped = "fn f(x: K) -> u8 {\n    match x {\n        K::A => {\n            // why\n            (g(\n                1,\n                2,\n            ))\n        }\n        K::B => { 2 }\n        K::C => 3,\n    }\n}";
        let two_steps =
            "fn f(x: K) -> u8 { match x { K::A => { let y = g(1, 2); y }, K::B => 2, K::C => 3 } }";
        let nested_block = "fn f(x: K) -> u8 { match x { K::A => h(unsafe { g(1); g(2) }), K::B => 2, K::C => 3 } }";
        let rust = |source: &str| first_complexity(rust_findings, source);

        assert_eq!(rust(one_line), 1);
        assert_eq!(rust(wrapped), 1);
        assert_eq!(rust(two_steps), 2);
        assert_eq!(rust(nested_block), 2);
    }

    #[test]
    fn a_rust_closure_is_scored_apart_from_the_function_around_it() {
        let bound = "fn f(a: bool, b: bool) { let go = || { if a { x(); } if b { y(); } }; go(); }";
        let scores = rust_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(scores, [1, 3], "the closure holds its own branches");
    }

    #[test]
    fn a_kotlin_lambda_bound_to_a_val_is_scored_apart_from_the_function_around_it() {
        let bound = "fun f(a: Boolean, b: Boolean) {\n    val go = { if (a) x(); if (b) y() }\n    go()\n}\n";
        let scores = kotlin_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(scores, [1, 3], "the lambda holds its own branches");
    }

    #[test]
    fn a_csharp_lambda_bound_to_a_variable_is_scored_apart_from_the_method_around_it() {
        let bound = "class C {\n    void M(bool a, bool b) {\n        System.Action go = () => { if (a) X(); if (b) Y(); };\n        go();\n    }\n}\n";
        let scores = csharp_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(scores, [1, 3], "the lambda holds its own branches");
    }

    #[test]
    fn a_typescript_arrow_bound_to_a_variable_is_scored_apart_from_the_function_around_it() {
        let bound = "function f(a: boolean, b: boolean) {\n  const go = () => { if (a) { x(); } if (b) { y(); } };\n  go();\n}\n";
        let scores = typescript_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(scores, [1, 3], "the arrow holds its own branches");
    }

    #[test]
    fn an_fsharp_function_expression_bound_by_let_is_scored_apart_from_the_function_around_it() {
        let bound = "module M\n\nlet f (a: bool) (b: bool) =\n    let go = fun () -> (if a then x () else ()); (if b then y () else ())\n    go ()\n";
        let scores = fsharp_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(
            scores,
            [1, 3],
            "the function expression holds its own branches"
        );
    }

    #[test]
    fn a_kotlin_anonymous_function_bound_to_a_val_is_scored_apart_from_the_function_around_it() {
        let bound = "fun f(a: Boolean, b: Boolean) {\n    val go = fun() { if (a) x(); if (b) y() }\n    go()\n}\n";
        let scores = kotlin_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(
            scores,
            [1, 3],
            "the anonymous function holds its own branches"
        );
    }

    #[test]
    fn a_cpp_lambda_bound_to_a_variable_is_scored_apart_from_the_function_around_it() {
        let bound = "void f(bool a, bool b) {\n    auto go = [&] { if (a) x(); if (b) y(); };\n    go();\n}\n";
        let scores = cpp_findings(cyclomatic, bound, &every_callable())
            .iter()
            .map(Reported::number)
            .collect::<Vec<_>>();
        assert_eq!(scores, [1, 3], "the lambda holds its own branches");
    }

    #[test]
    fn every_language_counts_flat_arms_once_and_working_arms_each() {
        // Each source has three flat arms and one arm of two steps, and is exhaustive: 2 outcomes.
        assert_eq!(
            first_complexity(
                rust_findings,
                "fn f(x: K) -> u8 { match x { K::A => 1, K::B => g(2), K::C => K::D(3), _ => { h(); 4 } } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                fsharp_findings,
                "let f x =\n    match x with\n    | A -> 1\n    | B -> g 2 |> Some\n    | C -> (D 3)\n    | _ ->\n        let y = h ()\n        y + 4\n"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                typescript_findings,
                "function f(x: K) { switch (x) { case 1: return 1; case 2: case 3: { return g(2); } case 4: h(); break; default: h(); return 4; } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                kotlin_findings,
                "fun f(x: Int): Int { return when (x) { 1 -> 1; 2 -> g(2); 3 -> { D(3) }; else -> { h(); 4 } } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                csharp_findings,
                "class C { int F(int x) { switch (x) { case 1: return 1; case 2: case 3: { return G(2); } case 4: H(); break; default: H(); return 4; } } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                cpp_findings,
                "int f(int x) { switch (x) { case 1: return 1; case 2: case 3: { return g(2); } case 4: h(); break; default: h(); return 4; } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                erlang_findings,
                "f(X) -> case X of a -> 1; b -> g(2); c -> {d, 3}; _ -> h(), 4 end."
            ),
            2
        );
    }

    #[test]
    fn the_clauses_of_an_erlang_function_are_measured_as_one_function() {
        let first = "f(X) when X > 0 -> case X of 1 -> a; N when N > 1 -> b; _ -> c end";
        let second = "f(X) -> case X of 1 -> d; N when N > 1 -> e; _ -> g end";
        let alone = |clause: &str| first_complexity(erlang_findings, &format!("{clause}."));
        let together = erlang_findings(
            cyclomatic,
            &format!("{first};\n{second}.\n"),
            &every_callable(),
        );

        assert_eq!(together.len(), 1);
        // The clauses share the one path a function starts from.
        assert_eq!(together[0].number(), alone(first) + alone(second) - 1);
        // A different arity, or a function between, is another function.
        let other_arity = erlang_findings(
            cyclomatic,
            &format!("{first};\n{}.\n", second.replace("f(X)", "f(X, Y)")),
            &every_callable(),
        );
        assert_eq!(other_arity.len(), 2);
    }

    #[test]
    fn a_guard_keeps_an_arm_from_being_flat_in_every_language_that_has_one() {
        assert_eq!(
            first_complexity(
                rust_findings,
                "fn f(x: K) -> u8 { match x { K::A => 1, K::B(n) if n > 1 => 2, _ => 3 } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                fsharp_findings,
                "let f x =\n    match x with\n    | A -> 1\n    | B n when n > 1 -> 2\n    | _ -> 3\n"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                csharp_findings,
                "class C { int F(object x) { switch (x) { case 1: return 1; case int n when n > 1: return 2; default: return 3; } } }"
            ),
            2
        );
        assert_eq!(
            first_complexity(
                erlang_findings,
                "f(X) -> case X of a -> 1; N when N > 1 -> 2; _ -> 3 end."
            ),
            2
        );
    }

    #[test]
    fn a_when_without_a_subject_is_a_chain_of_conditions_and_none_of_its_entries_is_flat() {
        let with_subject = "fun f(x: Int): Int { return when (x) { 1 -> 1; 2 -> 2; else -> 3 } }";
        let without = "fun f(x: Int): Int { return when { x > 1 -> 1; x < 0 -> 2; else -> 3 } }";

        assert_eq!(first_complexity(kotlin_findings, with_subject), 1);
        assert_eq!(first_complexity(kotlin_findings, without), 3);
    }

    #[test]
    fn the_advice_is_to_extract_the_arms_when_half_of_the_paths_are_in_working_arms() {
        let arm = "            a = g()\n            h(a)\n";
        let dispatcher = format!(
            "def f(x):\n    match x:\n        case 1:\n{arm}        case 2:\n{arm}        case _:\n{arm}"
        );
        let found = reported(&dispatcher);

        assert_eq!(
            found[0].message,
            "High cyclomatic complexity: 3. 3 of its paths are in branches of a match statement that do their own work. Keep the dispatch: move the work of each such branch into a named function, so that the branch only names its case and hands over."
        );
    }

    #[test]
    fn the_decisions_inside_a_working_arm_count_toward_the_advice() {
        let one_large_arm = "def f(x, a):\n    match x:\n        case 1:\n            if a:\n                pass\n            if a:\n                pass\n            if a:\n                pass\n        case _:\n            return 1\n";

        assert!(
            reported(one_large_arm)[0]
                .message
                .starts_with("High cyclomatic complexity: 5. 4 of its paths are in branches")
        );
    }

    #[test]
    fn the_advice_stays_general_when_the_paths_come_from_elsewhere() {
        let arm = "            a = g()\n            h(a)\n";
        let mixed = format!(
            "def f(x):\n    if x:\n        pass\n    if x:\n        pass\n    if x:\n        pass\n    match x:\n        case 1:\n{arm}        case _:\n            return 1\n"
        );
        let chain = "fun f(x: Int): Int { return when { x > 1 -> 1; x < 0 -> 2; else -> 3 } }";

        assert_eq!(
            reported(&mixed)[0].message,
            "High cyclomatic complexity: 5. Consider extracting each coherent decision into a named function, so that no one function has many independent paths."
        );
        assert_eq!(
            kotlin_findings(cyclomatic, chain, &every_callable())[0].message,
            "High cyclomatic complexity: 3. Consider extracting each coherent decision into a named function, so that no one function has many independent paths."
        );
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
