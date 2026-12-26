//! # Rust control flow
//!
//! What the Rust adapter knows about control flow: the outcomes of a `match`, the cognitive role
//! of a node, and the short-circuit operators.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::cognitive_syntax::{BooleanSyntax, classify};

use crate::languages::{
    Arm, ArmSyntax, BooleanOperator, CognitiveIncrement, CognitiveStructure, Dispatch,
};
use crate::traversal::named_children;

pub const IF_EXPRESSION: &str = "if_expression";
pub const FOR_EXPRESSION: &str = "for_expression";
pub const WHILE_EXPRESSION: &str = "while_expression";
pub const LOOP_EXPRESSION: &str = "loop_expression";
pub const MATCH_EXPRESSION: &str = "match_expression";
const BODY: &str = "body";

/// What makes the body of a `match` arm one step or several.
pub const ARM_SYNTAX: ArmSyntax = ArmSyntax {
    wrappers: &["block", "parenthesized_expression", "expression_statement"],
    terminators: &[],
    steps: &["let_declaration"],
    chains: &[],
};

/// The arms of a `match`: an arm is guarded when its pattern has an `if`, and its body is its
/// value.
///
/// invariant: a `match` that compiles is exhaustive, so there is no unmatched path.
pub fn dispatch<'tree>(node: Node<'tree>, _parsed: &ParsedSource) -> Option<Dispatch<'tree>> {
    if node.kind_name() != MATCH_EXPRESSION {
        return None;
    }
    let arms = node
        .child_by_field_name(BODY)
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|child| child.kind_name() == "match_arm")
        .map(|arm| Arm {
            guarded: arm
                .child_by_field_name("pattern")
                .is_some_and(|pattern| pattern.child_by_field_name("condition").is_some()),
            body: arm.child_by_field_name("value").into_iter().collect(),
        })
        .collect();
    Some(Dispatch {
        arms,
        has_unmatched_path: false,
    })
}

/// A `match` is one structure whose arms are a level deeper; the rest is shared syntax.
pub fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 4] = [
        IF_EXPRESSION,
        FOR_EXPRESSION,
        WHILE_EXPRESSION,
        LOOP_EXPRESSION,
    ];
    if node.kind_name() == MATCH_EXPRESSION {
        let arms = node.child_by_field_name(BODY).into_iter().collect();
        return Some(CognitiveStructure::Flow(
            CognitiveIncrement::Structural,
            arms,
        ));
    }
    classify(&DECISIONS, node, parsed)
}

const BOOLEANS: BooleanSyntax = BooleanSyntax {
    expression: "binary_expression",
    and: &["&&"],
    or: &["||"],
};

pub fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    BOOLEANS.operator_of(node)
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use crate::detectors::cognitive::cognitive;
    use crate::detectors::test_support::rust_findings;
    use crate::options::Options;

    /// The cognitive complexity of each callable of a source, in source order.
    fn scores(source: &str) -> Vec<i64> {
        let mut options = Options::default();
        options.cognitive.medium = 0;
        rust_findings(cognitive, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect()
    }

    #[test]
    fn what_is_inside_a_closure_is_a_level_deeper_for_the_function_around_it() {
        let direct = "fn f(ready: bool) {\n    if ready { deliver(); }\n}\n";
        let in_closure = "fn f(ready: bool) {\n    let action = || { if ready { deliver(); } };\n    action();\n}\n";
        let nested = "fn f(items: &[i32]) {\n    items.iter().for_each(|item| {\n        if *item > 0 {\n            if *item > 1 { consume(item); }\n        }\n    });\n}\n";

        assert_eq!(scores(direct), [1]);
        // The function around the closure, then the closure measured alone.
        assert_eq!(scores(in_closure), [2, 1]);
        assert_eq!(scores(nested), [5, 3]);
    }
}
