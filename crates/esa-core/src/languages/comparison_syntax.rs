//! # Comparison syntax
//!
//! Reads equality comparisons from grammars that spell one as a binary node: an operand, an
//! anonymous operator token, and an operand.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{ComparisonPolarity, EqualityComparison};
use crate::traversal::children;

/// How a language spells its equality and inequality operators.
pub struct ComparisonOperators {
    pub equal: &'static [&'static str],
    pub not_equal: &'static [&'static str],
}

impl ComparisonOperators {
    /// Which comparison an operator spelled `operator` makes, if any.
    pub fn polarity(&self, operator: &str) -> Option<ComparisonPolarity> {
        if self.equal.contains(&operator) {
            Some(ComparisonPolarity::Equal)
        } else if self.not_equal.contains(&operator) {
            Some(ComparisonPolarity::NotEqual)
        } else {
            None
        }
    }
}

/// The comparison a node of the kind `binary_kind` makes, as a list of none or one.
///
/// invariant: the operator is the first anonymous child spelled as one of `operators`, and the
/// node must have exactly two other children. Any other kind, operator, or shape yields nothing.
pub fn binary_comparisons<'tree>(
    operators: &ComparisonOperators,
    binary_kind: &str,
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<EqualityComparison<'tree>> {
    if node.kind_name() != binary_kind {
        return Vec::new();
    }
    let parts = children(node);
    let operator = parts.iter().find_map(|part| {
        let polarity = (!part.is_named())
            .then(|| operators.polarity(&parsed.text_of(*part)))
            .flatten()?;
        Some((part.id(), polarity))
    });
    let Some((token, polarity)) = operator else {
        return Vec::new();
    };
    let operands: Vec<Node> = parts
        .into_iter()
        .filter(|part| part.id() != token)
        .collect();
    match operands.as_slice() {
        [left, right] => vec![EqualityComparison {
            left: *left,
            right: *right,
            polarity,
        }],
        _ => Vec::new(),
    }
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    const OPERATORS: ComparisonOperators = ComparisonOperators {
        equal: &["===", "=="],
        not_equal: &["!=="],
    };

    /// The comparisons of every node of a TypeScript source, as `left operator right` with the
    /// polarity spelled out.
    fn comparisons(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::TypeScript, source).unwrap();
        let mut found = Vec::new();
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step {
                for comparison in binary_comparisons(&OPERATORS, "binary_expression", node, &parsed)
                {
                    let relation = match comparison.polarity {
                        ComparisonPolarity::Equal => "equals",
                        ComparisonPolarity::NotEqual => "differs from",
                    };
                    found.push(format!(
                        "{} {relation} {}",
                        parsed.text_of(comparison.left),
                        parsed.text_of(comparison.right)
                    ));
                }
            }
        }
        found
    }

    #[test]
    fn each_listed_operator_yields_a_comparison_with_its_polarity() {
        assert_eq!(
            comparisons("a === 1; b == 'x'; c !== d;"),
            ["a equals 1", "b equals 'x'", "c differs from d"]
        );
    }

    #[test]
    fn other_operators_and_other_node_kinds_yield_nothing() {
        assert_eq!(
            comparisons("a != 1; b < 2; f(c, d); e = 3;"),
            Vec::<String>::new()
        );
    }
}
