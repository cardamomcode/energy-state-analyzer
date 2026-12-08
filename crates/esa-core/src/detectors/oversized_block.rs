//! # Oversized block
//!
//! Reports a nested block that holds too much work of its own: an arm of a `match`, `switch`,
//! `when`, or Erlang `case`, a branch of an `if`, the body of a loop, the protected body of a
//! `try`, a handler, a cleanup body, and an anonymous function.
//!
//! A function reads as a sequence of steps, and a nested block is a step of it that has grown
//! steps of its own. A long one hides what surrounds it: the other arms, the `else`, the
//! handler of a `try`, the end of a loop. It is a function in all but name, and it cannot be
//! read, named, or tested by itself. The advice is to keep the construct and move the block's
//! work into a named function.
//!
//! decision: one rule and one measure for every kind of block. Rules that measured a `try` by
//! its share of the function, or a handler in lines, were replaced by this one: a reader can
//! check a count of steps against a limit without knowing the rule.
//! decision: a dispatch as a whole is never a block. Many arms that each hand over are a table
//! and read as one; only an arm is measured.

use std::collections::HashSet;

use esa_grammars::Node;

use super::block_steps::{is_block, is_callable, size};
use super::inversion::guard_candidates;
use crate::analyze::Document;
use crate::languages::branch_syntax::{chain_branches, loop_body};
use crate::languages::{CallableView, CognitiveStructure, LanguageAdapter};
use crate::options::BlockThresholds;
use crate::test_file::is_test_file;
use crate::traversal::{Step, has_kind, is_comment, named_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// What kind of block one is, for the wording of its finding.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Construct {
    /// An arm of a dispatch.
    Dispatch,
    /// A branch of a conditional that has an alternative.
    Conditional,
    /// What a conditional without an alternative runs.
    Condition,
    Loop,
    /// The `else` of a loop, or of a `try`, which runs when the loop was not left early or the
    /// protected body did not fail.
    Else,
    /// The protected body of a `try`.
    Protected,
    Handler,
    Cleanup,
    AnonymousFunction,
}

/// One body the rule measures.
struct Block<'tree> {
    construct: Construct,
    /// Where the finding points: the arm, the clause, the loop, the `try`, or the anonymous
    /// function.
    anchor: Node<'tree>,
    body: Vec<Node<'tree>>,
}

/// Where the finding for a branch of a conditional points: the conditional for its first
/// branch, the `else` or `elif` clause for a branch that has one, and otherwise the branch.
fn branch_anchor<'tree>(
    language: &LanguageAdapter,
    conditional: Node<'tree>,
    body: Node<'tree>,
) -> Node<'tree> {
    match body.parent() {
        Some(parent) if parent == conditional && is_first_after_condition(conditional, body) => {
            parent
        }
        Some(parent) if !has_kind(parent, language.kinds.if_statement) => parent,
        _ => body,
    }
}

/// Whether a body is what a conditional runs when its condition holds: the only named node
/// before it is the condition.
fn is_first_after_condition(conditional: Node, body: Node) -> bool {
    named_children(conditional)
        .into_iter()
        .filter(|part| !is_comment(*part))
        .nth(1)
        == Some(body)
}

/// The body of an anonymous function. Where the grammar has no node for it, the body is what
/// the function holds besides its parameters.
fn anonymous_body<'tree>(node: Node<'tree>, view: &CallableView<'tree>) -> Vec<Node<'tree>> {
    if view.body != node {
        return vec![view.body];
    }
    let holds_parameter = |part: Node| {
        view.parameters.iter().any(|parameter| {
            part.start_byte() <= parameter.start_byte() && parameter.end_byte() <= part.end_byte()
        })
    };
    named_children(node)
        .into_iter()
        .filter(|part| !holds_parameter(*part))
        .collect()
}

/// The arms of a dispatch, each a block anchored at its arm.
fn arms_of<'tree>(document: &Document<'tree>, node: Node<'tree>) -> Option<Vec<Block<'tree>>> {
    let language = document.language;
    let dispatch = (language.dispatch)(node, document.parsed)?;
    let arms = dispatch.arms.into_iter().filter_map(|arm| {
        let anchor = arm.body.first()?.parent()?;
        Some(Block {
            construct: Construct::Dispatch,
            anchor: if is_block(language, anchor) {
                anchor.parent().unwrap_or(anchor)
            } else {
                anchor
            },
            body: arm.body,
        })
    });
    Some(arms.collect())
}

/// What a scan of one file remembers between nodes.
struct Scan {
    /// The conditionals that continue another as its `else if`, by node identity.
    continued: HashSet<usize>,
    /// The conditions the inversion rule advises to turn into guard clauses, by node identity.
    guards: HashSet<usize>,
}

/// The branches of a conditional, each a block.
///
/// decision: a conditional without an alternative is left to the inversion rule where that
/// rule reports it. Its advice is a guard clause, which removes the block, and two findings on
/// one condition would give competing advice. Where the inversion rule is switched off, the
/// block is measured like any other.
/// invariant: a conditional that continues another as its `else if` gives none; its branches
/// belong to the conditional it continues.
fn branches_of<'tree>(
    document: &Document<'tree>,
    node: Node<'tree>,
    scan: &mut Scan,
) -> Vec<Block<'tree>> {
    let language = document.language;
    if scan.continued.contains(&node.id()) {
        return Vec::new();
    }
    let (branches, chain) = chain_branches(language, node);
    scan.continued.extend(chain.iter().map(Node::id));
    let one_sided = branches.len() < FEWEST_ALTERNATIVES;
    if one_sided && scan.guards.contains(&node.id()) {
        return Vec::new();
    }
    branches
        .into_iter()
        .map(|body| Block {
            construct: if one_sided {
                Construct::Condition
            } else {
                Construct::Conditional
            },
            anchor: branch_anchor(language, node, body),
            body: vec![body],
        })
        .collect()
}

/// The protected body of a `try` and each of its handlers and cleanup bodies, each a block.
fn boundary_blocks<'tree>(document: &Document<'tree>, node: Node<'tree>) -> Vec<Block<'tree>> {
    let Some(region) = (document.language.error_handling_region)(node) else {
        return Vec::new();
    };
    let protected = Block {
        construct: Construct::Protected,
        anchor: region.anchor,
        body: region.protected_items,
    };
    let recovery = region.recovery_bodies.into_iter().map(|body| Block {
        construct: if body.is_cleanup {
            Construct::Cleanup
        } else {
            Construct::Handler
        },
        anchor: body.anchor,
        body: body.items,
    });
    std::iter::once(protected).chain(recovery).collect()
}

/// The blocks a node has: the arms of a dispatch, the branches of a conditional, the body of
/// a loop, the bodies of a `try`, or the body of an anonymous function.
///
/// decision: an anonymous function written as a block after a call is left out. A Kotlin
/// trailing lambda is how the language writes builders and scopes (`buildString { … }`,
/// `runBlocking { … }`), where the block is the body of a function in all but syntax.
/// decision: in a test file an anonymous function is left out too. Test frameworks take the
/// body of a test as one (`it("…", () => { … })`, `test ("…", fun _ -> …)`), and a test is as
/// long as the scenario it walks through.
fn blocks_of<'tree>(
    document: &Document<'tree>,
    node: Node<'tree>,
    scan: &mut Scan,
) -> Vec<Block<'tree>> {
    let language = document.language;
    if let Some(arms) = arms_of(document, node) {
        return arms;
    }
    if has_kind(node, language.kinds.if_statement) {
        return branches_of(document, node, scan);
    }
    if is_else_of_loop_or_try(language, node) {
        return loop_body(language, node)
            .map(|body| Block {
                construct: Construct::Else,
                anchor: node,
                body: vec![body],
            })
            .into_iter()
            .collect();
    }
    if language.loop_kinds.contains(&node.kind()) {
        return loop_body(language, node)
            .map(|body| Block {
                construct: Construct::Loop,
                anchor: node,
                body: vec![body],
            })
            .into_iter()
            .collect();
    }
    if (language.cognitive_structure)(node, document.parsed) == Some(CognitiveStructure::Closure)
        && !(language.is_trailing_block)(node)
        && !is_test_file(document.file_name)
    {
        return (language.callable_views)(node, document.parsed)
            .into_iter()
            .map(|view| Block {
                construct: Construct::AnonymousFunction,
                anchor: node,
                body: anonymous_body(node, &view),
            })
            .collect();
    }
    boundary_blocks(document, node)
}

/// Whether a node is the `else` of a loop or of a `try`: a clause kind the conditional shares,
/// under something that is not a conditional.
///
/// decision: it is a block of its own. It is as long as the work written in it, and nothing
/// else measures it: the loop's body and the protected body stop before it.
fn is_else_of_loop_or_try(language: &LanguageAdapter, node: Node) -> bool {
    let under_loop = || {
        node.parent()
            .is_some_and(|parent| language.loop_kinds.contains(&parent.kind()))
    };
    has_kind(node, language.kinds.else_clause)
        && ((language.is_try_else_clause)(node) || under_loop())
}

/// A conditional has branches to compare when it has at least this many.
const FEWEST_ALTERNATIVES: usize = 2;

/// A branch that is over the low threshold, with where it is and what encloses it.
struct Oversized<'tree> {
    block: Block<'tree>,
    steps: i64,
    /// The callable the branch is written in, by node identity; `None` at the top of a file.
    /// An anonymous function is its own, so that it is not hidden by a branch around it and
    /// hides the branches inside it.
    callable: Option<usize>,
}

/// The nearest callable around a node.
fn enclosing_callable(document: &Document, node: Node) -> Option<usize> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if is_callable(document, ancestor) {
            return Some(ancestor.id());
        }
        current = ancestor.parent();
    }
    None
}

impl Oversized<'_> {
    fn span(&self) -> (usize, usize) {
        let first = self.block.body.first().map_or(0, |node| node.start_byte());
        let last = self.block.body.last().map_or(0, |node| node.end_byte());
        (first, last)
    }

    /// Whether this branch is inside another one of the same callable.
    fn is_inside(&self, other: &Oversized) -> bool {
        let (start, end) = self.span();
        let (outer_start, outer_end) = other.span();
        self.callable == other.callable
            && outer_start <= start
            && end <= outer_end
            && (outer_start, outer_end) != (start, end)
    }
}

fn severity(thresholds: BlockThresholds, steps: i64) -> Severity {
    if steps > thresholds.high {
        Severity::High
    } else if steps > thresholds.medium {
        Severity::Medium
    } else {
        Severity::Low
    }
}

/// What a block is called in its finding, and what to do about it.
fn wording(language: &LanguageAdapter, construct: Construct) -> (String, &'static str) {
    match construct {
        Construct::Dispatch => (
            format!("this branch of {}", language.dispatch_advice),
            "Keep the dispatch: move the work of the branch into a named function, so that the branch only names its case and hands over.",
        ),
        Construct::Conditional => (
            format!("this branch of an {}", language.branch_chain_name),
            "Keep the condition: move the work of the branch into a named function, so that both alternatives can be read together.",
        ),
        Construct::Condition => (
            "the body of this condition".to_owned(),
            "Move its work into a named function, so that the condition and what follows it can be read together.",
        ),
        Construct::Loop => (
            "the body of this loop".to_owned(),
            "Move the work of one round into a named function, so that the loop shows what it goes over and the work has a name.",
        ),
        Construct::Else => (
            "the else of this loop or try".to_owned(),
            "Move its work into a named function, so that the loop or the handlers can be read next to what follows them.",
        ),
        Construct::Protected => (
            "this protected block".to_owned(),
            "Move its work into a named function, or protect only the steps whose failures the handlers are for, so that the handlers can be read next to what they guard.",
        ),
        Construct::Handler => (
            "this handler".to_owned(),
            "Move the recovery into a named function, so that it has a name and can be tested by itself.",
        ),
        Construct::Cleanup => (
            "this cleanup block".to_owned(),
            "Move the cleanup into a named function, so that it has a name and can be tested by itself.",
        ),
        Construct::AnonymousFunction => (
            "this anonymous function".to_owned(),
            "Make it a named function, so that it has a name and can be tested by itself.",
        ),
    }
}

/// The finding's message: what is too large, by how much, and what to do about it.
fn message(document: &Document, found: &Oversized, limit: i64) -> String {
    let (name, advice) = wording(document.language, found.block.construct);
    format!(
        "Oversized block: {name} has {} steps (more than {limit}). {advice}",
        found.steps
    )
}

/// Report every block whose size exceeds the low threshold, in source order.
///
/// decision: of several oversized blocks inside one another in the same callable, only the
/// outermost is reported. Its size already includes the others, and extracting it is the first
/// step either way.
/// invariant: an anonymous function is measured without what encloses it, and what encloses it
/// counts it as one step, so an anonymous function and the branch around it are reported
/// independently.
pub fn oversized_block(document: &Document) -> Vec<Violation> {
    let thresholds = document.options.oversized_block;
    let guards = if document.options.rules.is_enabled(Rule::Inversion) {
        guard_candidates(document)
    } else {
        Vec::new()
    };
    let mut scan = Scan {
        continued: HashSet::new(),
        guards: guards.iter().map(Node::id).collect(),
    };
    let oversized: Vec<Oversized> = walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node) => Some(node),
            Step::Leave(_) => None,
        })
        .flat_map(|node| blocks_of(document, node, &mut scan))
        .filter_map(|block| {
            let steps = size(document, &block.body) as i64;
            (steps > thresholds.low).then(|| Oversized {
                callable: match block.construct {
                    Construct::AnonymousFunction => Some(block.anchor.id()),
                    _ => enclosing_callable(document, block.anchor),
                },
                block,
                steps,
            })
        })
        .collect();
    oversized
        .iter()
        .filter(|found| !oversized.iter().any(|other| found.is_inside(other)))
        .map(|found| {
            let start = document.parsed.start_of(found.block.anchor);
            Violation {
                line: start.line,
                column: start.column,
                rule: Rule::OversizedBlock,
                severity: severity(thresholds, found.steps),
                message: message(document, found, thresholds.low),
                hotspots: Vec::new(),
                measure: Some(found.steps),
            }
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
    use crate::options::Options;

    /// One language's findings of a detector for a source.
    type Findings = fn(fn(&Document) -> Vec<Violation>, &str, &Options) -> Vec<Reported>;

    /// Every branch of more than one step is reported, so a test reads sizes off the findings.
    fn every_branch() -> Options {
        Options {
            oversized_block: BlockThresholds {
                low: 1,
                medium: 3,
                high: 5,
            },
            ..Options::default()
        }
    }

    /// The findings as `(line, steps)`.
    fn sizes(findings: Findings, source: &str) -> Vec<(usize, i64)> {
        findings(oversized_block, source, &every_branch())
            .iter()
            .map(|found| (found.line, found.number()))
            .collect()
    }

    #[test]
    fn a_branch_is_measured_in_steps_at_any_depth() {
        let source = "def f(x):\n    match x:\n        case 1:\n            return 1\n        case _:\n            a = g()\n            if a:\n                h(a)\n                h(x)\n            return a\n";

        // The fallback has three statements, and two more inside its `if`.
        assert_eq!(sizes(python_findings, source), [(4, 5)]);
    }

    #[test]
    fn a_conditional_has_one_block_for_each_branch() {
        let one_sided = "def f(x):\n    start()\n    if x:\n        a()\n        b()\n        c()\n    finish()\n    report()\n";
        let two_sided = "def f(x):\n    if x:\n        a()\n        b()\n    elif x > 1:\n        a()\n    else:\n        a()\n        b()\n        c()\n";

        assert_eq!(sizes(python_findings, one_sided), [(2, 3)]);
        assert_eq!(sizes(python_findings, two_sided), [(1, 2), (6, 3)]);
    }

    #[test]
    fn a_condition_the_inversion_rule_reports_is_left_to_that_rule() {
        // The condition encloses most of the function, so the advice is a guard clause.
        let dominant = "def f(x):\n    if x:\n        first_step()\n        second_step()\n        third_step()\n";
        let chain = "def f(x, y):\n    if x:\n        if y:\n            first_step()\n            second_step()\n";
        let without_inversion = Options {
            rules: crate::options::RuleSelection::Only([Rule::OversizedBlock].into()),
            ..every_branch()
        };

        assert_eq!(sizes(python_findings, dominant), []);
        assert_eq!(sizes(python_findings, chain), []);
        assert_eq!(
            python_findings(oversized_block, dominant, &without_inversion).len(),
            1
        );
    }

    #[test]
    fn the_body_of_a_loop_is_a_block_in_every_language_that_has_loops() {
        assert_eq!(
            sizes(
                python_findings,
                "def f(xs):\n    for x in xs:\n        a(x)\n        b(x)\n    while g():\n        a(1)\n        b(1)\n        c(1)\n"
            ),
            [(1, 2), (4, 3)]
        );
        assert_eq!(
            sizes(
                rust_findings,
                "fn f(xs: &[u8]) {\n    for x in xs {\n        a(x);\n        b(x);\n    }\n    loop {\n        a(1);\n        b(1);\n        c(1);\n    }\n}\n"
            ),
            [(1, 2), (5, 3)]
        );
        assert_eq!(
            sizes(
                fsharp_findings,
                "let f xs =\n    for x in xs do\n        a x\n        b x\n\n    while g () do\n        a 1\n        b 1\n        c 1\n"
            ),
            [(1, 2), (5, 3)]
        );
        assert_eq!(
            sizes(
                typescript_findings,
                "function f(xs: number[]) {\n    for (const x of xs) {\n        a(x);\n        b(x);\n    }\n    do {\n        a(1);\n        b(1);\n        c(1);\n    } while (g());\n}\n"
            ),
            [(1, 2), (5, 3)]
        );
        assert_eq!(
            sizes(
                kotlin_findings,
                "fun f(xs: List<Int>) {\n    for (x in xs) {\n        a(x)\n        b(x)\n    }\n    do {\n        a(1)\n        b(1)\n        c(1)\n    } while (g())\n}\n"
            ),
            [(1, 2), (5, 3)]
        );
        assert_eq!(
            sizes(
                csharp_findings,
                "class C {\n    void F(int[] xs) {\n        foreach (var x in xs) {\n            A(x);\n            B(x);\n        }\n        while (G()) {\n            A(1);\n            B(1);\n            C(1);\n        }\n    }\n}\n"
            ),
            [(2, 2), (6, 3)]
        );
        assert_eq!(
            sizes(
                cpp_findings,
                "void f(std::vector<int>& xs) {\n    for (auto x : xs) {\n        a(x);\n        b(x);\n    }\n    while (g()) {\n        a(1);\n        b(1);\n        c(1);\n    }\n}\n"
            ),
            [(1, 2), (5, 3)]
        );
    }

    #[test]
    fn a_protected_body_a_handler_and_a_cleanup_are_each_a_block() {
        // Each source protects two steps, handles with three, and cleans up with two.
        assert_eq!(
            sizes(
                python_findings,
                "def f(x):\n    try:\n        a(x)\n        b(x)\n    except Failure:\n        a(1)\n        b(1)\n        c(1)\n    finally:\n        a(2)\n        b(2)\n"
            ),
            [(1, 2), (4, 3), (8, 2)]
        );
        assert_eq!(
            sizes(
                typescript_findings,
                "function f(x: number) {\n    try {\n        a(x);\n        b(x);\n    } catch (error) {\n        a(1);\n        b(1);\n        c(1);\n    } finally {\n        a(2);\n        b(2);\n    }\n}\n"
            ),
            [(1, 2), (4, 3), (8, 2)]
        );
        assert_eq!(
            sizes(
                kotlin_findings,
                "fun f(x: Int) {\n    try {\n        a(x)\n        b(x)\n    } catch (error: Failure) {\n        a(1)\n        b(1)\n        c(1)\n    } finally {\n        a(2)\n        b(2)\n    }\n}\n"
            ),
            [(1, 2), (4, 3), (8, 2)]
        );
        assert_eq!(
            sizes(
                csharp_findings,
                "class C {\n    void F(int x) {\n        try {\n            A(x);\n            B(x);\n        } catch (Failure) {\n            A(1);\n            B(1);\n            C(1);\n        } finally {\n            A(2);\n            B(2);\n        }\n    }\n}\n"
            ),
            [(2, 2), (5, 3), (9, 2)]
        );
        assert_eq!(
            sizes(
                cpp_findings,
                "void f(int x) {\n    try {\n        a(x);\n        b(x);\n    } catch (const Failure& error) {\n        a(1);\n        b(1);\n        c(1);\n    }\n}\n"
            ),
            [(1, 2), (4, 3)]
        );
        assert_eq!(
            sizes(
                fsharp_findings,
                "let f x =\n    try\n        a x\n        b x\n    with\n    | Failure _ ->\n        a 1\n        b 1\n        c 1\n\nlet g x =\n    try\n        a x\n        b x\n    finally\n        a 2\n        b 2\n"
            ),
            [(1, 2), (5, 3), (11, 2), (14, 2)]
        );
        assert_eq!(
            sizes(
                erlang_findings,
                "f(X) ->\n    try\n        a(X),\n        b(X)\n    catch\n        error:_ ->\n            a(1),\n            b(1),\n            c(1)\n    after\n        a(2),\n        b(2)\n    end.\n"
            ),
            [(1, 2), (5, 3), (9, 2)]
        );
    }

    #[test]
    fn each_kind_of_block_is_named_in_its_finding() {
        let named = |source: &str| -> Vec<String> {
            python_findings(oversized_block, source, &every_branch())
                .iter()
                .map(|found| {
                    let (_, rest) = found.message.split_once(": ").unwrap();
                    rest.split(" has ").next().unwrap().to_owned()
                })
                .collect()
        };

        assert_eq!(
            named("def f(xs):\n    for x in xs:\n        a(x)\n        b(x)\n"),
            ["the body of this loop"]
        );
        assert_eq!(
            named(
                "def f(x):\n    try:\n        a(x)\n        b(x)\n    except Failure:\n        a(1)\n        b(1)\n    finally:\n        a(2)\n        b(2)\n"
            ),
            ["this protected block", "this handler", "this cleanup block"]
        );
        assert_eq!(
            named(
                "def f(x):\n    start()\n    if x:\n        a()\n        b()\n    finish()\n    report()\n"
            ),
            ["the body of this condition"]
        );
    }

    #[test]
    fn a_dispatch_whose_arms_only_hand_over_is_one_step_of_the_block_around_it() {
        let table = "def f(xs):\n    for x in xs:\n        match x:\n            case 1:\n                a()\n            case 2:\n                b()\n            case _:\n                c()\n";
        let working = "def f(xs):\n    for x in xs:\n        match x:\n            case 1:\n                a()\n            case _:\n                b()\n                c()\n";

        assert_eq!(sizes(python_findings, table), []);
        // The loop holds the match (1) and the two steps of the arm that works.
        assert_eq!(sizes(python_findings, working), [(1, 3)]);
    }

    #[test]
    fn of_branches_inside_one_another_only_the_outermost_is_reported() {
        let source = "def f(x):\n    if x:\n        if x > 1:\n            a()\n            b()\n        else:\n            c()\n    else:\n        d()\n";

        // The outer branch holds the inner conditional (1) and its three statements.
        assert_eq!(sizes(python_findings, source), [(1, 4)]);
    }

    #[test]
    fn a_function_defined_in_a_branch_is_one_step_and_is_not_looked_into() {
        let source = "def f(x):\n    if x:\n        def action():\n            a()\n            b()\n            c()\n        run(action)\n    else:\n        d()\n";

        assert_eq!(sizes(python_findings, source), [(1, 2)]);
    }

    #[test]
    fn the_severity_follows_the_three_thresholds() {
        let branch = |statements: usize| {
            format!(
                "def f(x):\n    if x:\n{}    else:\n        b()\n",
                "        a()\n".repeat(statements)
            )
        };
        let severity = |statements: usize| {
            python_findings(oversized_block, &branch(statements), &every_branch())
                .first()
                .map(|found| found.severity)
        };

        assert_eq!(severity(1), None);
        assert_eq!(severity(2), Some(Severity::Low));
        assert_eq!(severity(4), Some(Severity::Medium));
        assert_eq!(severity(6), Some(Severity::High));
    }

    #[test]
    fn nothing_is_reported_at_the_default_thresholds_for_ten_steps() {
        let branch = |statements: usize| {
            format!(
                "def f(x):\n    if x:\n{}    else:\n        b()\n",
                "        a()\n".repeat(statements)
            )
        };
        let found =
            |statements| python_findings(oversized_block, &branch(statements), &Options::default());

        assert_eq!(found(10), []);
        assert_eq!(found(11)[0].severity, Severity::Low);
        assert_eq!(
            found(11)[0].message,
            "Oversized block: this branch of an if/elif has 11 steps (more than 10). Keep the condition: move the work of the branch into a named function, so that both alternatives can be read together."
        );
    }

    #[test]
    fn every_language_measures_an_arm_and_both_branches_of_a_conditional() {
        // Each source has an arm of three steps, a then-branch of two, and an else-branch of three.
        assert_eq!(
            sizes(
                rust_findings,
                "fn f(x: K) {\n    match x {\n        K::A => 1,\n        _ => {\n            let a = g();\n            h(a);\n            a\n        }\n    };\n    if x.ok() {\n        g();\n        h()\n    } else if x.no() {\n        g()\n    } else {\n        g();\n        h();\n        k()\n    }\n}\n"
            ),
            [(3, 3), (9, 2), (14, 3)]
        );
        assert_eq!(
            sizes(
                fsharp_findings,
                "let f x =\n    match x with\n    | A -> 1\n    | _ ->\n        let a = g ()\n        h a\n        a\n\nlet g x =\n    if ok x then\n        g ()\n        h ()\n    elif no x then\n        g ()\n    else\n        g ()\n        h ()\n        k ()\n"
            ),
            [(3, 3), (9, 2), (15, 3)]
        );
        assert_eq!(
            sizes(
                typescript_findings,
                "function f(x: K) {\n    switch (x) {\n        case 1:\n            return 1;\n        default:\n            g();\n            h();\n            return 2;\n    }\n    if (x) {\n        g();\n        h();\n    } else if (y) g();\n    else {\n        g();\n        h();\n        k();\n    }\n}\n"
            ),
            [(4, 3), (9, 2), (13, 3)]
        );
        assert_eq!(
            sizes(
                kotlin_findings,
                "fun f(x: Int) {\n    when (x) {\n        1 -> g()\n        else -> {\n            g()\n            h()\n            k()\n        }\n    }\n    if (x > 1) {\n        g()\n        h()\n    } else if (x < 0) {\n        g()\n    } else {\n        g()\n        h()\n        k()\n    }\n}\n"
            ),
            [(3, 3), (9, 2), (14, 3)]
        );
        assert_eq!(
            sizes(
                csharp_findings,
                "class C {\n    void F(int x) {\n        switch (x) {\n            case 1:\n                return;\n            default:\n                G();\n                H();\n                break;\n        }\n        if (x > 1) {\n            G();\n            H();\n        } else if (x < 0) G();\n        else {\n            G();\n            H();\n            K();\n        }\n    }\n}\n"
            ),
            [(5, 2), (10, 2), (14, 3)]
        );
        assert_eq!(
            sizes(
                cpp_findings,
                "void f(int x) {\n    switch (x) {\n        case 1:\n            return;\n        default:\n            g();\n            h();\n            break;\n    }\n    if (x > 1) {\n        g();\n        h();\n    } else if (x < 0) g();\n    else {\n        g();\n        h();\n        k();\n    }\n}\n"
            ),
            [(4, 2), (9, 2), (13, 3)]
        );
        assert_eq!(
            sizes(
                erlang_findings,
                "f(X) ->\n    case X of\n        a -> 1;\n        _ ->\n            A = g(),\n            h(A),\n            A\n    end.\n"
            ),
            [(3, 3)]
        );
    }

    #[test]
    fn an_anonymous_function_is_a_branch_and_a_kotlin_trailing_lambda_is_not() {
        let passed =
            "fun f(xs: List<Int>) {\n    xs.forEach({\n        g(it)\n        h(it)\n    })\n}\n";
        let trailing =
            "fun f(xs: List<Int>) {\n    xs.forEach {\n        g(it)\n        h(it)\n    }\n}\n";
        let arrow = "const f = (x: number) => {\n    g(x);\n    h(x);\n    return x;\n};\n";

        assert_eq!(sizes(kotlin_findings, passed), [(1, 2)]);
        assert_eq!(sizes(kotlin_findings, trailing), []);
        assert_eq!(sizes(typescript_findings, arrow), [(0, 3)]);
    }

    #[test]
    fn an_anonymous_function_in_a_test_file_is_not_a_branch_and_an_arm_there_still_is() {
        let source = "def f(x):\n    match x:\n        case 1:\n            a()\n            b()\n        case _:\n            c()\n";
        let arrow = "it('works', () => {\n    g();\n    h();\n});\n";
        let in_test_file = |source: &str| {
            crate::detectors::test_support::python_findings_in(
                "test_module.py",
                oversized_block,
                source,
                &every_branch(),
            )
            .len()
        };

        let arrow_in_test_file = crate::detectors::test_support::typescript_findings_in(
            "a.test.ts",
            oversized_block,
            arrow,
            &every_branch(),
        );

        assert_eq!(in_test_file(source), 1);
        assert_eq!(sizes(typescript_findings, arrow), [(0, 2)]);
        assert_eq!(arrow_in_test_file.len(), 0);
    }

    #[test]
    fn an_erlang_fun_is_measured_by_the_expressions_of_its_clause() {
        let source =
            "f(Xs) ->\n    lists:foreach(fun(X) ->\n        g(X),\n        h(X)\n    end, Xs).\n";

        assert_eq!(sizes(erlang_findings, source), [(1, 2)]);
    }

    #[test]
    fn an_anonymous_function_and_the_branch_around_it_are_measured_apart() {
        let source = "function f(x: number) {\n    if (x) {\n        run(() => {\n            g();\n            h();\n        });\n        k();\n    } else {\n        k();\n    }\n}\n";

        assert_eq!(sizes(typescript_findings, source), [(1, 2), (2, 2)]);
    }

    #[test]
    fn a_formatter_adding_braces_around_a_body_does_not_change_its_size() {
        let braced = "function f(xs: number[]) {\n    for (const x of xs) {\n        switch (x) {\n            case 1: {\n                a();\n                b();\n                c();\n            }\n            break;\n            default:\n                d();\n        }\n    }\n}\n";
        let bare = "function f(xs: number[]) {\n    for (const x of xs) {\n        switch (x) {\n            case 1:\n                a();\n                b();\n                c();\n                break;\n            default:\n                d();\n        }\n    }\n}\n";
        let wrapped = "function f(xs: number[]) {\n    for (const x of xs) {\n        if (x) {\n            {\n                a();\n                b();\n                c();\n            }\n        } else {\n            d();\n        }\n    }\n}\n";
        let plain = "function f(xs: number[]) {\n    for (const x of xs) {\n        if (x) {\n            a();\n            b();\n            c();\n        } else {\n            d();\n        }\n    }\n}\n";

        assert_eq!(
            sizes(typescript_findings, braced),
            sizes(typescript_findings, bare)
        );
        assert_eq!(
            sizes(typescript_findings, wrapped),
            sizes(typescript_findings, plain)
        );
    }

    #[test]
    fn a_body_without_a_block_is_a_step_of_its_own() {
        let braceless = "function f(xs: number[]) {\n    if (g()) {\n        for (const x of xs) a(x);\n        for (const x of xs) b(x);\n        while (g()) c();\n    } else {\n        d();\n    }\n}\n";
        let braced = "function f(xs: number[]) {\n    if (g()) {\n        for (const x of xs) { a(x); }\n        for (const x of xs) { b(x); }\n        while (g()) { c(); }\n    } else {\n        d();\n    }\n}\n";
        let sequence = "let f xs =\n    if g () then\n        for x in xs do\n            a x\n            b x\n    else\n        ()\n";
        let protected = "let f x =\n    if g () then\n        try\n            a 1\n            b 1\n        with _ ->\n            a 2\n            b 2\n    else\n        ()\n";

        assert_eq!(
            sizes(typescript_findings, braceless),
            sizes(typescript_findings, braced)
        );
        assert_eq!(sizes(fsharp_findings, sequence), [(1, 3)]);
        assert_eq!(sizes(fsharp_findings, protected), [(1, 5)]);
    }

    #[test]
    fn the_else_of_a_loop_and_of_a_try_is_a_block() {
        let looped = "def f(xs):\n    for x in xs:\n        a(x)\n    else:\n        b()\n        c()\n        d()\n";
        let tried = "def f():\n    try:\n        a()\n    except Failure:\n        b()\n    else:\n        c()\n        d()\n        e()\n";

        assert_eq!(sizes(python_findings, looped), [(3, 3)]);
        assert_eq!(sizes(python_findings, tried), [(5, 3)]);
    }
}
