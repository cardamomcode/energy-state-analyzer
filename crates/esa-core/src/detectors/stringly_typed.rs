//! # Stringly-typed control flow
//!
//! The part of primitive obsession that looks at a function's body: a variable compared against
//! several distinct string literals is standing in for an enumeration.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::{Node, NodeKind};

use super::callables::own_nodes;
use super::primitive_obsession::finding;
use crate::analyze::Document;
use crate::languages::{ComparisonPolarity, EqualityComparison};
use crate::text::without_delimiters;
use crate::violation::{Severity, Violation};

/// A variable is stringly typed from three distinct compared strings on.
///
/// decision: these are heuristics of this detector, not published settings, so they are constants
/// here and not options.
const MIN_DISTINCT_VALUES: usize = 3;
/// The most string values a message lists.
const SAMPLE_SIZE: usize = 4;
/// Text in the reference's string order: by UTF-16 unit.
type OrderedText = Vec<u16>;

fn ordered(text: &str) -> OrderedText {
    text.encode_utf16().collect()
}

/// The strings each variable name is compared against, with the name's first compared occurrence.
#[derive(Default)]
struct StringChoices<'tree> {
    by_name: BTreeMap<OrderedText, (BTreeSet<OrderedText>, Node<'tree>)>,
}

impl<'tree> StringChoices<'tree> {
    fn record(
        &mut self,
        document: &Document,
        variable: Node<'tree>,
        values: impl IntoIterator<Item = String>,
    ) {
        let name = ordered(&document.parsed.text_of(variable));
        let (known, _) = self
            .by_name
            .entry(name)
            .or_insert_with(|| (BTreeSet::new(), variable));
        known.extend(values.into_iter().map(|value| ordered(&value)));
    }
}

/// The variable and string content of an equality between a variable and a string literal, in
/// either order.
fn string_equality<'tree>(
    document: &Document,
    comparison: &EqualityComparison<'tree>,
) -> Option<(Node<'tree>, String)> {
    let language = document.language;
    let is_variable = |node: Node| {
        language
            .variable_reference_kinds
            .contains(&node.kind_name())
    };
    let is_string = |node: Node| language.kinds.string_literals.contains(&node.kind_name());
    let (variable, literal) = if is_variable(comparison.left) && is_string(comparison.right) {
        (comparison.left, comparison.right)
    } else if is_variable(comparison.right) && is_string(comparison.left) {
        (comparison.right, comparison.left)
    } else {
        return None;
    };
    without_delimiters(&document.parsed.text_of(literal)).map(|content| (variable, content))
}

/// Add what one node contributes: its equalities with strings, then its membership tests, then
/// its string-dispatching match.
fn record_node<'tree>(document: &Document, node: Node<'tree>, choices: &mut StringChoices<'tree>) {
    let language = document.language;
    // decision: only equality counts. An inequality excludes one value; it does not choose among
    // the variable's string states.
    for comparison in (language.equality_comparisons)(node, document.parsed) {
        if comparison.polarity == ComparisonPolarity::Equal
            && let Some((variable, value)) = string_equality(document, &comparison)
        {
            choices.record(document, variable, [value]);
        }
    }
    for comparison in (language.membership_comparisons)(node, document.parsed) {
        if language
            .variable_reference_kinds
            .contains(&comparison.left.kind_name())
            && !comparison.values.is_empty()
        {
            choices.record(document, comparison.left, comparison.values);
        }
    }
    if let Some((scrutinee, cases)) = (language.match_string_cases)(node) {
        let values = cases
            .into_iter()
            .filter_map(|case| without_delimiters(&document.parsed.text_of(case)));
        choices.record(document, scrutinee, values.collect::<Vec<String>>());
    }
}

/// A low finding for each variable name compared against three or more distinct string literals
/// under `root`, in the order of the names, at the name's first compared occurrence.
///
/// invariant: a function definition nested under `root` is not read; it is a root of its own.
/// tradeoff: names are grouped by spelling, so block scopes, anonymous callables, and shadowed
/// names are not told apart; an if/elif chain and a match on the same name add up.
pub fn stringly_typed_control_flow(document: &Document, root: Node) -> Vec<Violation> {
    let mut choices = StringChoices::default();
    for node in own_nodes(document, root) {
        record_node(document, node, &mut choices);
    }
    let shown = |text: &OrderedText| String::from_utf16_lossy(text);
    choices
        .by_name
        .iter()
        .filter(|(_, (values, _))| values.len() >= MIN_DISTINCT_VALUES)
        .map(|(name, (values, first_occurrence))| {
            let sample: Vec<String> = values.iter().take(SAMPLE_SIZE).map(shown).collect();
            let suffix = if values.len() > sample.len() { ", …" } else { "" };
            let message = format!(
                "Stringly-typed control flow: '{}' is compared against {} distinct string literals ({}{suffix}). Consider {} to catch typos and get exhaustiveness checking.",
                shown(name),
                values.len(),
                sample.join(", "),
                document.language.closed_set_advice
            );
            finding(document, *first_occurrence, Severity::Low, message)
        })
        .collect()
}
