//! # Rust literals
//!
//! What the Rust adapter knows about literals: where a string literal is a pattern (a match arm,
//! an `if let` or `while let`, the second argument of `matches!`), what an equality compares,
//! and how a number is spelled.

use std::sync::LazyLock;

use esa_grammars::{Node, NodeKind, ParsedSource};
use regex::Regex;

use crate::languages::comparison_syntax::ComparisonOperators;
use crate::languages::{CasePatternSyntax, EqualityComparison, FieldSlot};
use crate::traversal::{children, named_children};

pub const STRING_LITERAL: &str = "string_literal";
pub const INTEGER_LITERAL: &str = "integer_literal";
pub const FLOAT_LITERAL: &str = "float_literal";
pub const CHAR_LITERAL: &str = "char_literal";
pub const BOOLEAN_LITERAL: &str = "boolean_literal";
pub const SCOPED_IDENTIFIER: &str = "scoped_identifier";
const DIGIT_SEPARATOR: &str = "_";
/// The literal kinds a constructor can wrap and still be compared as that literal.
const LITERAL_KINDS: [&str; 5] = [
    STRING_LITERAL,
    INTEGER_LITERAL,
    FLOAT_LITERAL,
    CHAR_LITERAL,
    BOOLEAN_LITERAL,
];

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["=="],
    not_equal: &["!="],
};

/// A numeric type suffix at the end of a literal, with the separator that may precede it.
static TYPE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("_?(?:u(?:8|16|32|64|128|size)|i(?:8|16|32|64|128|size)|f(?:32|64))$")
        .expect("the pattern is valid")
});

/// The standard-library macro whose second argument is a pattern.
const MATCHES_MACRO: &str = "matches";
const TOKEN_TREE: &str = "token_tree";
const IDENTIFIER: &str = "identifier";

fn is_matches_name(name: Node, parsed: &ParsedSource) -> bool {
    parsed.text_of(name) == MATCHES_MACRO
}

/// Whether a token tree holds the arguments of `matches!`: as a parsed invocation of `matches`
/// or of a path ending in it, or as the tokens `matches` `!` in front of the tree inside another
/// macro's arguments, as in `assert!(matches!(…))`.
fn is_matches_arguments(tree: Node, parsed: &ParsedSource) -> bool {
    match tree.parent() {
        Some(invocation) if invocation.kind_name() == "macro_invocation" => invocation
            .child_by_field_name("macro")
            .and_then(|name| {
                if name.kind_name() == SCOPED_IDENTIFIER {
                    name.child_by_field_name("name")
                } else {
                    Some(name)
                }
            })
            .is_some_and(|name| is_matches_name(name, parsed)),
        Some(enclosing) if enclosing.kind_name() == TOKEN_TREE => {
            let preceding: Vec<Node> = children(enclosing)
                .into_iter()
                .take_while(|sibling| sibling.id() != tree.id())
                .collect();
            match preceding.as_slice() {
                [.., name, bang] => {
                    bang.kind_name() == "!"
                        && name.kind_name() == IDENTIFIER
                        && is_matches_name(*name, parsed)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether a top-level item of a `matches!` argument tree is in its pattern: after the first
/// comma and before any guard `if`.
///
/// invariant: a guard never counts. `Some(v) if v == "x"` compares with `"x"`; it does not match
/// it as a pattern.
fn is_in_matches_pattern(arguments: Node, item: Node) -> bool {
    let tokens = children(arguments);
    let keyword = |spelling: &str| {
        tokens
            .iter()
            .position(|token| !token.is_named() && token.kind_name() == spelling)
    };
    let position = tokens.iter().position(|token| token.id() == item.id());
    match (position, keyword(",")) {
        (Some(at), Some(comma)) => at > comma && keyword("if").is_none_or(|guard| at < guard),
        _ => false,
    }
}

/// Whether a literal directly inside the token tree `tree` is in the pattern of a `matches!`.
/// The search climbs through enclosing token trees to the nearest `matches!` arguments and tests
/// the item it came through there.
fn is_matches_pattern(tree: Node, literal: Node, parsed: &ParsedSource) -> bool {
    if tree.kind_name() != TOKEN_TREE {
        return false;
    }
    let (mut current, mut item) = (tree, literal);
    loop {
        if is_matches_arguments(current, parsed) {
            return is_in_matches_pattern(current, item);
        }
        match current.parent() {
            Some(enclosing) if enclosing.kind_name() == TOKEN_TREE => {
                item = current;
                current = enclosing;
            }
            _ => return false,
        }
    }
}

/// invariant: the guard of a match arm sits inside its `match_pattern` as the `condition` field
/// and is not a pattern.
fn is_pattern_slot(parent: Node, child: Node, parsed: &ParsedSource) -> bool {
    let is_arm_pattern = parent.kind_name() == "match_pattern"
        && parent
            .child_by_field_name("condition")
            .is_none_or(|guard| guard.id() != child.id());
    is_arm_pattern
        || FieldSlot {
            parent_kind: "let_condition",
            field: "pattern",
        }
        .holds(parent, child)
        || is_matches_pattern(parent, child, parsed)
}

/// Patterns may nest: or-patterns and constructor patterns such as `Some("a" | "b")` wrap the
/// literal.
pub const CASE_PATTERNS: CasePatternSyntax = CasePatternSyntax {
    wrappers: &[
        "or_pattern",
        "tuple_struct_pattern",
        "tuple_pattern",
        "slice_pattern",
        "struct_pattern",
        "field_pattern",
        "reference_pattern",
        "captured_pattern",
    ],
    is_pattern_slot,
};

/// What opens a hexadecimal literal. `f` is one of its digits.
const HEXADECIMAL_PREFIX: &str = "0x";
/// The letter that opens a float suffix, `f32` or `f64`.
const FLOAT_SUFFIX_LETTER: char = 'f';

/// A numeric literal as plain digits: without its type suffix and its digit separators.
///
/// invariant: a hexadecimal literal has no float suffix. The `f32` of `0x1f32` is three of its
/// digits, so the literal is 7,986 and not 1.
pub fn numeric_literal_text(node: Node, parsed: &ParsedSource) -> String {
    let text = parsed.text_of(node);
    let suffix_start = TYPE_SUFFIX
        .find(&text)
        .filter(|suffix| {
            let is_float_suffix = suffix
                .as_str()
                .trim_start_matches(DIGIT_SEPARATOR)
                .starts_with(FLOAT_SUFFIX_LETTER);
            !(is_float_suffix && text.starts_with(HEXADECIMAL_PREFIX))
        })
        .map_or(text.len(), |suffix| suffix.start());
    text[..suffix_start].replace(DIGIT_SEPARATOR, "")
}

/// Whether a callee names a constructor: an identifier, or the last name of a path, that starts
/// with a capital letter.
fn is_constructor(callee: Node, parsed: &ParsedSource) -> bool {
    let name = match callee.kind_name() {
        SCOPED_IDENTIFIER => callee.child_by_field_name("name"),
        IDENTIFIER => Some(callee),
        _ => None,
    };
    name.and_then(|name| parsed.text_of(name).chars().next())
        .is_some_and(char::is_uppercase)
}

/// The literal a constructor call wraps, as in `Some("x")` or `Ok(3)`; any other operand is
/// returned as it is.
///
/// decision: a capitalized callee is a tuple struct or enum variant by naming convention. A
/// lowercase call stays opaque: its argument is an input, not the value compared.
fn constructor_literal<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Node<'tree> {
    let wrapped = (node.kind_name() == "call_expression")
        .then(|| {
            let callee = node.child_by_field_name("function")?;
            let arguments = named_children(node.child_by_field_name("arguments")?);
            match arguments.as_slice() {
                [only]
                    if is_constructor(callee, parsed)
                        && LITERAL_KINDS.contains(&only.kind_name()) =>
                {
                    Some(*only)
                }
                _ => None,
            }
        })
        .flatten();
    wrapped.unwrap_or(node)
}

/// The comparison a binary expression makes, with a literal inside a constructor as the operand.
pub fn equality_comparisons<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<EqualityComparison<'tree>> {
    let polarity = node
        .child_by_field_name("operator")
        .and_then(|operator| EQUALITY_OPERATORS.polarity(&parsed.text_of(operator)));
    match (
        node.kind_name() == "binary_expression",
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
        polarity,
    ) {
        (true, Some(left), Some(right), Some(polarity)) => vec![EqualityComparison {
            left: constructor_literal(left, parsed),
            right: constructor_literal(right, parsed),
            polarity,
        }],
        _ => Vec::new(),
    }
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    /// The plain digits of every numeric literal of a source, in source order.
    fn plain_digits(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        walk(parsed.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node)
                    if [INTEGER_LITERAL, FLOAT_LITERAL].contains(&node.kind_name()) =>
                {
                    Some(numeric_literal_text(node, &parsed))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_type_suffix_and_digit_separators_are_left_out() {
        assert_eq!(
            plain_digits("const A: [f64; 5] = [1_000u32, 7usize, 2.5f32, 1e3_f64, 0xFF_u8];"),
            ["5", "1000", "7", "2.5", "1e3", "0xFF"]
        );
    }

    #[test]
    fn the_letters_of_a_float_suffix_are_digits_of_a_hexadecimal_literal() {
        assert_eq!(
            plain_digits("const A: [u32; 4] = [0x1f32, 0x2f64, 0x1_f32, 0x1f32u32];"),
            ["4", "0x1f32", "0x2f64", "0x1f32", "0x1f32"]
        );
    }
}
