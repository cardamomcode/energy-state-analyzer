//! # Error shadowing
//!
//! The error-boundary family: three rules that each look at a `try` construct and its enclosing
//! function. Broad protected scope (`error-shadowing`) reports a boundary that protects most of
//! the function; recovery dominance (`recovery-dominance`) reports one whose handlers and cleanup
//! are most of the function; oversized recovery block (`oversized-recovery-block`) reports a
//! single handler or cleanup body with too many lines.
//!
//! decision: the three rules are evaluated independently at each boundary, so one boundary can
//! produce several findings. The existence of a boundary is never itself a finding.

use esa_grammars::Node;

use crate::analyze::Document;
use crate::body_lines;
use crate::languages::{ErrorHandlingRegion, LanguageAdapter};
use crate::options::ShareThresholds;
use crate::traversal::{Step, walk};
use crate::violation::{Rule, Severity, Violation};

/// A share is shown as a whole percentage.
const PERCENT: f64 = 100.0;

/// Every function definition in the tree, nested ones included, in source order.
fn functions<'tree>(document: &Document<'tree>) -> Vec<Node<'tree>> {
    walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node) if (document.language.is_function_definition)(node) => Some(node),
            _ => None,
        })
        .collect()
}

/// The boundaries that belong to a function, in source order.
///
/// invariant: a boundary inside a nested function belongs to that function only.
fn regions_in<'tree>(
    language: &LanguageAdapter,
    function: Node<'tree>,
) -> Vec<ErrorHandlingRegion<'tree>> {
    let mut regions = Vec::new();
    let mut walker = walk(function);
    while let Some(step) = walker.next() {
        let Step::Enter(node) = step else { continue };
        if node != function && (language.is_function_definition)(node) {
            walker.skip_children();
        } else if let Some(region) = (language.error_handling_region)(node) {
            regions.push(region);
        }
    }
    regions
}

/// How many logical items a function has.
///
/// decision: a `try` counts as its protected and recovery items, to any depth of nested
/// boundaries, while every other compound statement counts as one item. The total then measures
/// how much of the function a boundary spans without the insides of loops and conditions changing
/// the result.
fn function_item_count(language: &LanguageAdapter, function: Node) -> usize {
    let mut count = 0;
    let mut pending = (language.function_logical_items)(function);
    while let Some(item) = pending.pop() {
        match (language.error_handling_region)(item) {
            Some(region) => pending.extend(
                region
                    .protected_items
                    .into_iter()
                    .chain(region.recovery_items),
            ),
            None => count += 1,
        }
    }
    count
}

/// One share rule applied to one boundary: which rule, how it reads, and the items it measures.
struct ShareRule {
    rule: Rule,
    label: &'static str,
    advice: &'static str,
    thresholds: ShareThresholds,
    item_count: usize,
}

fn finding(
    document: &Document,
    anchor: Node,
    rule: Rule,
    severity: Severity,
    message: String,
) -> Violation {
    let start = document.parsed.start_of(anchor);
    Violation {
        line: start.line,
        column: start.column,
        rule,
        severity,
        message,
        hotspots: Vec::new(),
        measure: None,
    }
}

/// The finding of a share rule, when the measured items are numerous enough and a large enough
/// share of the function's items.
///
/// invariant: a boundary with fewer than `min_items` measured items is never reported, however
/// large its share; the share is compared before rounding, and is high severity from
/// `high_threshold` on.
fn share_finding(
    document: &Document,
    region: &ErrorHandlingRegion,
    function_items: usize,
    share_rule: &ShareRule,
) -> Option<Violation> {
    let enabled = document.options.rules.is_enabled(share_rule.rule);
    let thresholds = share_rule.thresholds;
    let numerous =
        i64::try_from(share_rule.item_count).is_ok_and(|count| count >= thresholds.min_items);
    if !enabled || !numerous || function_items == 0 {
        return None;
    }
    let share = share_rule.item_count as f64 / function_items as f64;
    if share < thresholds.threshold {
        return None;
    }
    let severity = if share >= thresholds.high_threshold {
        Severity::High
    } else {
        Severity::Medium
    };
    let message = format!(
        "{}: {} logical items ({}%) of {} function logical items. {}",
        share_rule.label,
        share_rule.item_count,
        // Halves round to the even percentage, as the reference's rounding does.
        (share * PERCENT).round_ties_even(),
        function_items,
        share_rule.advice
    );
    Some(finding(
        document,
        region.anchor,
        share_rule.rule,
        severity,
        message,
    ))
}

/// A medium finding at each handler or cleanup clause whose body has more lines than allowed.
fn oversized_findings(document: &Document, region: &ErrorHandlingRegion) -> Vec<Violation> {
    let max_lines = document.options.error_shadowing.recovery_block_max_lines;
    if !document
        .options
        .rules
        .is_enabled(Rule::OversizedRecoveryBlock)
    {
        return Vec::new();
    }
    region
        .recovery_bodies
        .iter()
        .filter_map(|body| {
            let lines = body_lines::count(&body.items, document.parsed);
            let oversized = i64::try_from(lines).is_ok_and(|lines| lines > max_lines);
            oversized.then(|| {
                let message = format!(
                    "Oversized recovery block: {lines} body lines exceeds the maximum of {max_lines}. Extract or simplify this handler or cleanup body."
                );
                finding(document, body.anchor, Rule::OversizedRecoveryBlock, Severity::Medium, message)
            })
        })
        .collect()
}

/// The findings at one boundary: broad protected scope, then recovery dominance, then each
/// oversized recovery body.
///
/// decision: recovery dominance needs a protected body of more than one line — around a single
/// protected call, handlers that outweigh it are the point of the boundary, not a smell.
fn boundary_findings(
    document: &Document,
    function_items: usize,
    region: &ErrorHandlingRegion,
) -> Vec<Violation> {
    let options = &document.options.error_shadowing;
    let protected_scope = ShareRule {
        rule: Rule::ErrorShadowing,
        label: "Broad protected scope",
        advice: "Narrow the protected region to operations this boundary can recover from.",
        thresholds: options.protected_scope,
        item_count: region.protected_items.len(),
    };
    let recovery = ShareRule {
        rule: Rule::RecoveryDominance,
        label: "Recovery/cleanup dominance",
        advice: "Extract or simplify recovery and cleanup policy so the happy path remains clear.",
        thresholds: options.recovery,
        item_count: region.recovery_items.len(),
    };
    let protects_several_lines = body_lines::count(&region.protected_body, document.parsed) > 1;
    share_finding(document, region, function_items, &protected_scope)
        .into_iter()
        .chain(
            protects_several_lines
                .then(|| share_finding(document, region, function_items, &recovery))
                .flatten(),
        )
        .chain(oversized_findings(document, region))
        .collect()
}

/// Report the error-boundary family: for each function in source order, for each of its
/// boundaries in source order, the findings of the rules that are switched on.
pub fn error_shadowing(document: &Document) -> Vec<Violation> {
    functions(document)
        .into_iter()
        .flat_map(|function| {
            let function_items = function_item_count(document.language, function);
            regions_in(document.language, function)
                .into_iter()
                .flat_map(move |region| boundary_findings(document, function_items, &region))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::detectors::test_support::{
        Reported, cpp_findings, csharp_findings, erlang_findings, fsharp_findings, kotlin_findings,
        python_findings, typescript_findings,
    };
    use crate::options::{ErrorShadowingOptions, Options, RuleSelection, ShareThresholds};

    /// `count` statements, each on its own line at the given indentation.
    fn statements(count: usize, indent: &str) -> String {
        (0..count)
            .map(|index| format!("{indent}step{index}()\n"))
            .collect()
    }

    /// How many statements a test function has before its `try`, inside it, and in its handler.
    struct Shape {
        before: usize,
        protected: usize,
        handled: usize,
    }

    /// A function of the given shape: statements, then a `try` with one handler.
    fn function(shape: Shape) -> String {
        format!(
            "def f():\n{}    try:\n{}    except Exception:\n{}",
            statements(shape.before, "    "),
            statements(shape.protected, "        "),
            statements(shape.handled, "        ")
        )
    }

    /// The findings as `(rule, severity, line)`.
    fn reported(source: &str, options: &Options) -> Vec<(Rule, Severity, usize)> {
        python_findings(error_shadowing, source, options)
            .into_iter()
            .map(|finding| (finding.rule, finding.severity, finding.line))
            .collect()
    }

    #[test]
    fn a_boundary_protecting_most_of_the_function_is_reported_at_the_try() {
        let found = python_findings(
            error_shadowing,
            &function(Shape {
                before: 1,
                protected: 8,
                handled: 1,
            }),
            &Options::default(),
        );

        assert_eq!(found.len(), 1);
        assert_eq!(
            (
                found[0].rule,
                found[0].severity,
                found[0].line,
                found[0].column
            ),
            (Rule::ErrorShadowing, Severity::High, 2, 4)
        );
        assert_eq!(
            found[0].message,
            "Broad protected scope: 8 logical items (80%) of 10 function logical items. Narrow the protected region to operations this boundary can recover from."
        );
    }

    #[test]
    fn comments_are_not_logical_items() {
        let plain = function(Shape {
            before: 1,
            protected: 2,
            handled: 5,
        });
        let commented = plain
            .replace(
                "    try:\n",
                &format!("{}    try:\n", "    # note\n".repeat(8)),
            )
            .replace("        step0()\n", "        # note\n        step0()\n");
        let defaults = Options::default();

        assert_eq!(
            reported(&plain, &defaults),
            [(Rule::RecoveryDominance, Severity::Medium, 2)]
        );
        assert_eq!(
            python_findings(error_shadowing, &commented, &defaults)
                .into_iter()
                .map(|finding| (finding.rule, finding.message))
                .collect::<Vec<_>>(),
            python_findings(error_shadowing, &plain, &defaults)
                .into_iter()
                .map(|finding| (finding.rule, finding.message))
                .collect::<Vec<_>>()
        );
    }

    /// A function of six statements and a boundary protecting two, with twelve comment lines
    /// inside the protected body, in each language that has such a boundary.
    #[test]
    fn a_commented_protected_body_is_no_broader_in_any_language() {
        type Findings = fn(fn(&Document) -> Vec<Violation>, &str, &Options) -> Vec<Reported>;
        let notes = |mark: &str| format!("{mark} note\n").repeat(12);
        let slashes = notes("//");
        let sources: [(&str, Findings, String); 6] = [
            (
                "TypeScript",
                typescript_findings,
                format!(
                    "function f() {{\n a(); b(); c(); d(); e(); g();\n try {{\n{slashes} h(); k();\n }} catch (x) {{ l(); }}\n}}\n"
                ),
            ),
            (
                "C#",
                csharp_findings,
                format!(
                    "class C {{ void F() {{\n A(); B(); D(); E(); G(); H();\n try {{\n{slashes} I(); J();\n }} catch (System.Exception) {{ K(); }}\n}} }}\n"
                ),
            ),
            (
                "C++",
                cpp_findings,
                format!(
                    "void f() {{\n a(); b(); c(); d(); e(); g();\n try {{\n{slashes} h(); k();\n }} catch (...) {{ l(); }}\n}}\n"
                ),
            ),
            (
                "Kotlin",
                kotlin_findings,
                format!(
                    "fun f() {{\n a(); b(); c(); d(); e(); g()\n try {{\n{slashes} h()\n k()\n }} catch (x: Exception) {{ l() }}\n}}\n"
                ),
            ),
            (
                "Erlang",
                erlang_findings,
                format!(
                    "f() ->\n a(), b(), c(), d(), e(), g(),\n try\n{} h(),\n k()\n catch\n _:_ -> l()\n end.\n",
                    notes("%%")
                ),
            ),
            (
                "F#",
                fsharp_findings,
                format!(
                    "let f () =\n    a ()\n    b ()\n    c ()\n    d ()\n    e ()\n    g ()\n    try\n{}        h ()\n        k ()\n    with _ -> l ()\n",
                    notes("        //")
                ),
            ),
        ];
        let every_item = Options {
            error_shadowing: ErrorShadowingOptions {
                protected_scope: ShareThresholds {
                    threshold: 0.0,
                    high_threshold: 2.0,
                    min_items: 1,
                },
                ..ErrorShadowingOptions::default()
            },
            ..Options::default()
        };

        for (language, findings, source) in sources {
            assert!(
                findings(error_shadowing, &source, &Options::default()).is_empty(),
                "{language}: comments made the scope broad"
            );
            let measured: Vec<String> = findings(error_shadowing, &source, &every_item)
                .into_iter()
                .filter(|finding| finding.rule == Rule::ErrorShadowing)
                .map(|finding| finding.message.chars().take(60).collect())
                .collect();
            assert_eq!(
                measured,
                ["Broad protected scope: 2 logical items (22%) of 9 function l"],
                "{language}"
            );
        }
    }

    #[test]
    fn an_except_star_handler_is_recovery() {
        let grouped = function(Shape {
            before: 1,
            protected: 2,
            handled: 5,
        })
        .replace("except Exception:", "except* Exception:");

        assert_eq!(
            reported(&grouped, &Options::default()),
            [(Rule::RecoveryDominance, Severity::Medium, 2)]
        );
    }

    #[test]
    fn the_share_decides_the_severity_and_too_few_items_are_never_reported() {
        let defaults = Options::default();
        // 8 of 15 is 53%: medium. 8 of 17 is 47%: below the threshold.
        assert_eq!(
            reported(
                &function(Shape {
                    before: 6,
                    protected: 8,
                    handled: 1
                }),
                &defaults
            ),
            [(Rule::ErrorShadowing, Severity::Medium, 7)]
        );
        assert!(
            reported(
                &function(Shape {
                    before: 8,
                    protected: 8,
                    handled: 1
                }),
                &defaults
            )
            .is_empty()
        );
        // 7 protected items are below the minimum of 8, although they are 88% of the function.
        assert!(
            reported(
                &function(Shape {
                    before: 0,
                    protected: 7,
                    handled: 1
                }),
                &defaults
            )
            .is_empty()
        );
    }

    #[test]
    fn dominant_recovery_is_reported_unless_one_line_is_protected() {
        let defaults = Options::default();
        let found = python_findings(
            error_shadowing,
            &function(Shape {
                before: 0,
                protected: 2,
                handled: 5,
            }),
            &defaults,
        );

        assert_eq!(
            (found[0].rule, found[0].severity),
            (Rule::RecoveryDominance, Severity::High)
        );
        assert_eq!(
            found[0].message,
            "Recovery/cleanup dominance: 5 logical items (71%) of 7 function logical items. Extract or simplify recovery and cleanup policy so the happy path remains clear."
        );
        assert!(
            reported(
                &function(Shape {
                    before: 0,
                    protected: 1,
                    handled: 5
                }),
                &defaults
            )
            .is_empty()
        );
    }

    #[test]
    fn handler_and_cleanup_items_are_measured_together_and_else_is_neither() {
        let source = format!(
            "def f():\n    try:\n{}    except A:\n{}    else:\n{}    finally:\n{}",
            statements(2, "        "),
            statements(3, "        "),
            statements(9, "        "),
            statements(3, "        ")
        );
        // 6 recovery items of 8 function items: the else clause's statements are not items.
        assert_eq!(
            reported(&source, &Options::default()),
            [(Rule::RecoveryDominance, Severity::High, 1)]
        );
    }

    #[test]
    fn each_oversized_body_is_reported_at_its_own_clause() {
        let source = format!(
            "def f():\n{}    try:\n        a()\n    except A:\n{}    finally:\n{}",
            statements(60, "    "),
            statements(21, "        "),
            statements(20, "        ")
        );
        let found = python_findings(error_shadowing, &source, &Options::default());

        assert_eq!(found.len(), 1);
        assert_eq!(
            (
                found[0].rule,
                found[0].severity,
                found[0].line,
                found[0].column
            ),
            (Rule::OversizedRecoveryBlock, Severity::Medium, 63, 4)
        );
        assert_eq!(
            found[0].message,
            "Oversized recovery block: 21 body lines exceeds the maximum of 20. Extract or simplify this handler or cleanup body."
        );
    }

    #[test]
    fn one_boundary_can_break_several_rules_and_each_rule_switches_alone() {
        let source = function(Shape {
            before: 0,
            protected: 8,
            handled: 21,
        });
        let all = [
            (Rule::ErrorShadowing, Severity::Medium, 1),
            (Rule::RecoveryDominance, Severity::High, 1),
            (Rule::OversizedRecoveryBlock, Severity::Medium, 10),
        ];
        // 8 of 29 items protected is 28%; lower the threshold so all three rules fire.
        let mut options = Options::default();
        options.error_shadowing.protected_scope.threshold = 0.25;
        assert_eq!(reported(&source, &options), all);

        for kept in all {
            options.rules = RuleSelection::Only(BTreeSet::from([kept.0]));
            assert_eq!(reported(&source, &options), [kept]);
        }
    }

    #[test]
    fn a_nested_function_owns_its_boundaries_and_a_nested_try_is_expanded() {
        let inner = format!(
            "    def g():\n        try:\n{}        except E:\n            pass\n",
            statements(8, "            ")
        );
        let outer = format!("def f():\n{}{inner}", statements(9, "    "));
        // The boundary is 8 of g's 9 items; f has 10 items, none of them in a boundary of its own.
        assert_eq!(
            reported(&outer, &Options::default()),
            [(Rule::ErrorShadowing, Severity::High, 11)]
        );

        let nested = format!(
            "def f():\n    try:\n        try:\n{}        except E:\n            pass\n    except E:\n        pass\n",
            statements(8, "            ")
        );
        // f has 8 + 1 + 1 items. The outer try protects 1 item, the inner one 8.
        assert_eq!(
            reported(&nested, &Options::default()),
            [(Rule::ErrorShadowing, Severity::High, 2)]
        );
    }

    #[test]
    fn a_half_percentage_rounds_to_the_even_number() {
        // 5 recovery items of 8: 62.5% is shown as 62%.
        let found = python_findings(
            error_shadowing,
            &function(Shape {
                before: 1,
                protected: 2,
                handled: 5,
            }),
            &Options::default(),
        );
        assert!(
            found[0].message.contains("(62%) of 8"),
            "{}",
            found[0].message
        );
    }
}
