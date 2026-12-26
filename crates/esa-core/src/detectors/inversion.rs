//! # Inversion
//!
//! Reports named functions whose main work sits inside conditions that could be inverted into
//! guard clauses, or failing that, whose conditions nest deeply. Each function gets at most one
//! finding, anchored at the condition the advice is about.

use esa_grammars::{Node, NodeKind};

use super::callables::function_definitions;
use crate::analyze::Document;
use crate::languages::{CognitiveIncrement, CognitiveStructure, LanguageAdapter};
use crate::text::is_js_blank;
use crate::traversal::{children, has_kind, is_comment, named_children};
use crate::violation::{Rule, Severity, Violation};

// decision: these limits are heuristics of this detector, not published or configurable metric
// values, so they are constants here and not options.

/// The share of a function's source span above which one conditional's body dominates it.
const DOMINANT_SPAN_RATIO: f64 = 0.5;
/// A dominant body has more statements than this.
const DOMINANT_BODY_STATEMENTS: usize = 2;
/// The fewest nested else-free conditions that get guard-clause advice.
const SHORTEST_GUARD_CHAIN: usize = 2;
/// The fewest conditional levels that get extraction advice.
const DEEP_CONDITION_LEVELS: usize = 3;

fn block_child<'tree>(language: &LanguageAdapter, node: Node<'tree>) -> Option<Node<'tree>> {
    children(node)
        .into_iter()
        .find(|child| has_kind(*child, language.kinds.block))
}

/// A function's block: a direct child, or a grandchild in a grammar that wraps the block in a
/// function-body node.
fn function_body<'tree>(language: &LanguageAdapter, function: Node<'tree>) -> Option<Node<'tree>> {
    block_child(language, function).or_else(|| {
        children(function)
            .into_iter()
            .find_map(|child| block_child(language, child))
    })
}

/// The executable statements of a block: its named children without comments and without nodes
/// that have no text.
///
/// invariant: a conditional or a return that the grammar wraps in an expression statement is
/// the wrapped node itself, because Rust's `if` and `return` are expressions.
fn statements<'tree>(document: &Document, block: Node<'tree>) -> Vec<Node<'tree>> {
    named_children(block)
        .into_iter()
        .filter(|child| !is_comment(*child) && !is_js_blank(&document.parsed.text_of(*child)))
        .map(|child| unwrapped(document.language, child))
        .collect()
}

/// The conditional or return an expression statement consists of, or the node itself.
fn unwrapped<'tree>(language: &LanguageAdapter, node: Node<'tree>) -> Node<'tree> {
    let named = named_children(node);
    let [only] = named.as_slice() else {
        return node;
    };
    let wraps_flow =
        is_conditional(language, *only) || language.return_kinds.contains(&only.kind_name());
    if has_kind(node, language.kinds.expression_statement) && wraps_flow {
        *only
    } else {
        node
    }
}

fn is_conditional(language: &LanguageAdapter, node: Node) -> bool {
    has_kind(node, language.kinds.if_statement)
}

/// Whether a conditional has any alternative: an `else if` branch, an else clause, or a bare
/// `else` keyword.
fn has_else(language: &LanguageAdapter, conditional: Node) -> bool {
    !(language.else_if_branches)(conditional).is_empty()
        || children(conditional).iter().any(|child| {
            has_kind(*child, language.kinds.else_clause)
                || language.else_keyword == Some(child.kind_name())
        })
}

/// Whether a statement ends a function the way a fallback `return` does: a return, or the plain
/// value a block yields in a language whose blocks have one.
fn is_fallback(language: &LanguageAdapter, statement: &Node) -> bool {
    language.return_kinds.contains(&statement.kind_name())
        || language.tail_value_kinds.contains(&statement.kind_name())
}

/// The conditional a function body consists of: its only statement, or its first of two when the
/// second is a return.
///
/// decision: guard advice needs a terminal function-level conditional. Following work and
/// statements between guard levels are never set aside to manufacture a validation chain.
fn terminal_conditional<'tree>(document: &Document, body: Node<'tree>) -> Option<Node<'tree>> {
    let is_if = |node: &Node| is_conditional(document.language, *node);
    match statements(document, body).as_slice() {
        [only] if is_if(only) => Some(*only),
        [first, fallback] if is_if(first) && is_fallback(document.language, fallback) => {
            Some(*first)
        }
        _ => None,
    }
}

/// The else-free conditionals nested directly in one another, outermost first, starting at
/// `conditional`: each holds the next as the only statement of its block.
///
/// invariant: empty when `conditional` itself has an alternative; a nested conditional with an
/// alternative ends the chain without joining it.
fn guard_chain<'tree>(document: &Document, conditional: Node<'tree>) -> Vec<Node<'tree>> {
    let language = document.language;
    let mut chain = Vec::new();
    let mut current = conditional;
    while !has_else(language, current) {
        chain.push(current);
        let nested = block_child(language, current)
            .map(|block| statements(document, block))
            .unwrap_or_default();
        match nested.as_slice() {
            [only] if is_conditional(language, *only) => current = *only,
            _ => break,
        }
    }
    chain
}

/// The deepest conditional under `body` with its level, or `None` when there is none. Of several
/// equally deep ones, the first in source order.
///
/// invariant: the alternatives of a conditional stay at its level; only branch bodies add one.
/// invariant: nested function definitions and closures are not entered.
/// decision: branch bodies come from the cognitive classification, so braces and `elif` spellings
/// are treated the same by both rules.
fn deepest_conditional<'tree>(
    document: &Document,
    body: Node<'tree>,
) -> Option<(usize, Node<'tree>)> {
    let language = document.language;
    let mut deepest: Option<(usize, Node)> = None;
    let continues = |parent: Node, node: Node| (language.else_if_branches)(parent).contains(&node);
    // Nodes still to visit, the next one last, each with whether it is an else-if branch of its
    // parent and the number of conditional levels enclosing it. The branches are read once for a
    // parent, not once for each of its children: a block has as many children as statements.
    let continued = body.parent().is_some_and(|parent| continues(parent, body));
    let mut pending = vec![(body, continued, 0usize)];

    while let Some((node, continued, depth)) = pending.pop() {
        let structure = (language.cognitive_structure)(node, document.parsed);
        if (language.is_function_definition)(node) || structure == Some(CognitiveStructure::Closure)
        {
            continue;
        }
        let conditional = is_conditional(language, node) || continued;
        if conditional && deepest.is_none_or(|(level, _)| depth + 1 > level) {
            deepest = Some((depth + 1, node));
        }
        let bodies = match structure {
            Some(CognitiveStructure::Flow(CognitiveIncrement::Hybrid, nested)) => nested,
            Some(CognitiveStructure::Flow(_, nested)) if conditional => nested,
            _ => Vec::new(),
        };
        let branches = (language.else_if_branches)(node);
        pending.extend(children(node).into_iter().rev().map(|child| {
            let level = depth + usize::from(bodies.contains(&child));
            (child, branches.contains(&child), level)
        }));
    }
    deepest
}

/// Whether a conditional's block holds most of the function: more than two statements and more
/// than half of the function's source span.
fn has_dominant_body(document: &Document, function: Node, conditional: Node) -> bool {
    block_child(document.language, conditional).is_some_and(|block| {
        let span = |node: Node| (node.end_byte() - node.start_byte()) as f64;
        statements(document, block).len() > DOMINANT_BODY_STATEMENTS
            && span(block) / span(function) > DOMINANT_SPAN_RATIO
    })
}

/// The conditions of a function that guard-clause advice is about, outermost first: a chain
/// of nested else-free conditions, or the one condition that encloses most of the function.
/// Empty when neither applies.
fn guard_conditions<'tree>(
    document: &Document,
    function: Node<'tree>,
    body: Node<'tree>,
) -> Vec<Node<'tree>> {
    let guards = terminal_conditional(document, body)
        .map(|first| guard_chain(document, first))
        .unwrap_or_default();
    match guards.as_slice() {
        [_, ..] if guards.len() >= SHORTEST_GUARD_CHAIN => guards,
        [only] if has_dominant_body(document, function, *only) => guards,
        _ => Vec::new(),
    }
}

/// The one piece of advice for a function, with the node it is about.
///
/// decision: at most one inversion finding per function, the most specific that applies — guard
/// chain, then dominant condition, then depth — so overlapping heuristics neither multiply the
/// score nor give competing advice.
fn recommendation<'tree>(
    document: &Document,
    function: Node<'tree>,
    body: Node<'tree>,
) -> Option<(Node<'tree>, String)> {
    let guards = guard_conditions(document, function, body);
    match guards.as_slice() {
        [first, _, ..] => Some((
            *first,
            format!(
                "These {} nested conditions keep the main operation indented. Consider {}, preserving the existing return values and fallthrough behavior.",
                guards.len(),
                document.language.guard_clauses_advice
            ),
        )),
        [only] => Some((
            *only,
            format!(
                "This condition encloses most of the function. Consider {} to bring the main operation to the top level, preserving the existing return values and fallthrough behavior.",
                document.language.guard_clause_advice
            ),
        )),
        [] => deepest_conditional(document, body).filter(|(depth, _)| *depth >= DEEP_CONDITION_LEVELS).map(|(depth, node)| {
            (
                node,
                format!(
                    "These conditions are nested {depth} levels deep. Consider extracting a named operation to reduce how many conditions readers must track."
                ),
            )
        }),
    }
}

/// Every named function with a block body, with that body, in source order.
fn functions_with_bodies<'tree>(document: &Document<'tree>) -> Vec<(Node<'tree>, Node<'tree>)> {
    function_definitions(document)
        .into_iter()
        .filter_map(|function| Some((function, function_body(document.language, function)?)))
        .collect()
}

/// Every condition in the file that this rule advises to turn into a guard clause.
///
/// The oversized block rule asks for these, so that the body of such a condition is not also
/// reported as a block that is too large: a guard clause removes the block.
pub fn guard_candidates<'tree>(document: &Document<'tree>) -> Vec<Node<'tree>> {
    functions_with_bodies(document)
        .into_iter()
        .flat_map(|(function, body)| guard_conditions(document, function, body))
        .collect()
}

/// Report every named function with a block body that warrants inversion advice, at medium
/// severity, in source order of the functions.
pub fn inversion(document: &Document) -> Vec<Violation> {
    functions_with_bodies(document)
        .into_iter()
        .filter_map(|(function, body)| {
            let (anchor, message) = recommendation(document, function, body)?;
            Some(Violation::new(
                Rule::Inversion,
                Severity::Medium,
                document.parsed.start_of(anchor),
                message,
            ))
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{python_findings, rust_findings};
    use crate::options::Options;

    /// The findings as `(line, first words of the message)`.
    fn reported(source: &str) -> Vec<(usize, String)> {
        python_findings(inversion, source, &Options::default())
            .into_iter()
            .map(|finding| {
                (
                    finding.line,
                    finding.message.split('.').next().unwrap().to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn nested_else_free_conditions_get_guard_advice_at_the_outermost() {
        let source =
            "def f(a, b):\n    if a:\n        if b:\n            work()\n    return None\n";
        let found = python_findings(inversion, source, &Options::default());

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 4, Severity::Medium)
        );
        assert_eq!(
            found[0].message,
            "These 2 nested conditions keep the main operation indented. Consider guard clauses, preserving the existing return values and fallthrough behavior."
        );
    }

    fn rust_messages(source: &str) -> Vec<String> {
        rust_findings(inversion, source, &Options::default())
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn a_rust_if_statement_and_a_plain_tail_value_make_a_guard_chain() {
        let source = "fn f(a: bool, b: bool) -> Option<u8> {\n    if a {\n        if b {\n            return work();\n        }\n    }\n    None\n}\n";

        assert_eq!(
            rust_messages(source),
            [
                "These 2 nested conditions keep the main operation indented. Consider early returns, or let-else guards for patterns, preserving the existing return values and fallthrough behavior."
            ]
        );
    }

    #[test]
    fn a_rust_tail_that_does_work_is_not_a_fallback_a_guard_could_replace() {
        let source = "fn f(a: bool, b: bool) -> u8 {\n    if a {\n        if b {\n            return 1;\n        }\n    }\n    fallback()\n}\n";

        assert!(rust_messages(source).is_empty());
    }

    #[test]
    fn one_rust_condition_that_holds_most_of_the_function_advises_an_early_return() {
        let source = "fn f(x: i32) -> i32 {\n    if x > 0 {\n        let a = 1;\n        let b = 2;\n        let c = a + b;\n        return c * x;\n    }\n    0\n}\n";

        assert_eq!(
            rust_messages(source),
            [
                "This condition encloses most of the function. Consider an early return, or a let-else guard for a pattern to bring the main operation to the top level, preserving the existing return values and fallthrough behavior."
            ]
        );
    }

    #[test]
    fn a_chain_ends_where_other_work_or_an_alternative_appears() {
        let work_between =
            "def f(a, b):\n    if a:\n        log()\n        if b:\n            work()\n";
        let alternative = "def f(a, b):\n    if a:\n        if b:\n            work()\n        else:\n            other()\n";

        assert!(reported(work_between).is_empty());
        assert!(reported(alternative).is_empty());
    }

    #[test]
    fn work_after_the_conditional_rules_out_guard_advice() {
        assert!(
            reported("def f(a, b):\n    if a:\n        if b:\n            work()\n    cleanup()\n")
                .is_empty()
        );
    }

    #[test]
    fn one_condition_around_most_of_the_function_gets_dominant_advice() {
        let source = "def f(a):\n    if a:\n        one()\n        two()\n        three()\n";
        assert_eq!(
            reported(source),
            [(1, "This condition encloses most of the function".to_owned())]
        );
        assert!(reported("def f(a):\n    if a:\n        one()\n        two()\n").is_empty());
    }

    #[test]
    fn deep_nesting_gets_extraction_advice_at_the_first_deepest_condition() {
        let source = "def f(a):\n    x = 1\n    if a:\n        y = 2\n        if a:\n            z = 3\n            if a:\n                pass\n            if a:\n                pass\n    return x\n";
        assert_eq!(
            reported(source),
            [(6, "These conditions are nested 3 levels deep".to_owned())]
        );
    }

    #[test]
    fn alternatives_stay_at_the_level_of_their_conditional() {
        let source = "def f(a):\n    x = 1\n    if a:\n        pass\n    elif a:\n        pass\n    else:\n        if a:\n            pass\n    return x\n";
        assert!(reported(source).is_empty());
    }

    #[test]
    fn a_nested_function_is_judged_on_its_own() {
        let source = "def outer(a):\n    x = 1\n    if a:\n        def inner(b):\n            if b:\n                if b:\n                    work()\n        y = 2\n    return x\n";
        assert_eq!(
            reported(source),
            [(
                4,
                "These 2 nested conditions keep the main operation indented".to_owned()
            )]
        );
    }

    #[test]
    fn a_return_and_a_bare_else_are_spelled_by_the_grammar_of_the_file() {
        use crate::languages::adapter_for;
        use esa_grammars::Grammar;

        let kotlin = adapter_for(Grammar::Kotlin);
        assert_eq!(kotlin.return_kinds, ["return_expression"]);
        assert_eq!(kotlin.else_keyword, Some("else"));
        let python = adapter_for(Grammar::Python);
        assert_eq!(python.return_kinds, ["return_statement"]);
        assert_eq!(python.else_keyword, None);
    }
}
