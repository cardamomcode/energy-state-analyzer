//! # Rust test code
//!
//! Recognizes tests written inside a production file: a test module, and a function marked as a
//! test.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::test_file::is_test_file;
use crate::traversal::{is_comment, named_children};

const ATTRIBUTE_ITEM: &str = "attribute_item";
const RUST_SUFFIX: &str = ".rs";
/// The attributes that mark a function as a test.
const TEST_ATTRIBUTES: [&str; 3] = ["test", "tokio::test", "async_std::test"];

/// The attribute inside an attribute item, when it holds exactly one.
fn attribute_of(item: Node) -> Option<Node> {
    if item.kind_name() != ATTRIBUTE_ITEM {
        return None;
    }
    match named_children(item).as_slice() {
        [attribute] => Some(*attribute),
        _ => None,
    }
}

/// Whether an attribute item is exactly `#[cfg(test)]`.
///
/// decision: a negation, a feature named `test`, and a compound configuration do not make code
/// test-only.
fn is_cfg_test(item: Node, parsed: &ParsedSource) -> bool {
    let Some(attribute) = attribute_of(item) else {
        return false;
    };
    let [name, arguments] = named_children(attribute)[..] else {
        return false;
    };
    parsed.text_of(name) == "cfg"
        && matches!(
            named_children(arguments).as_slice(),
            [only] if only.kind_name() == "identifier" && parsed.text_of(*only) == "test"
        )
}

/// Whether an attribute item is `#[test]` or an async runtime's test attribute.
fn is_test_attribute(item: Node, parsed: &ParsedSource) -> bool {
    attribute_of(item).is_some_and(|attribute| {
        matches!(
            named_children(attribute).as_slice(),
            [name] if TEST_ATTRIBUTES.contains(&parsed.text_of(*name).as_str())
        )
    })
}

/// Whether any of the attribute items in front of a node satisfies `marks`. The search stops at
/// the first sibling that is neither an attribute item nor a comment.
///
/// invariant: a comment between an attribute and its item, a doc comment included, does not
/// separate them; the attribute still applies to the item.
fn has_attribute(node: Node, marks: impl Fn(Node) -> bool) -> bool {
    std::iter::successors(node.prev_named_sibling(), |item| item.prev_named_sibling())
        .filter(|item| !is_comment(*item))
        .take_while(|item| item.kind_name() == ATTRIBUTE_ITEM)
        .any(marks)
}

/// Whether a node is a module of tests: a module named like a test file, or one directly under
/// `#[cfg(test)]`.
///
/// decision: only that module's subtree is test code. Production code beside it in the same file
/// is judged as usual.
fn is_test_module(node: Node, parsed: &ParsedSource) -> bool {
    node.kind_name() == "mod_item"
        && (node
            .child_by_field_name("name")
            .is_some_and(|name| is_test_file(&(parsed.text_of(name) + RUST_SUFFIX)))
            || has_attribute(node, |item| is_cfg_test(item, parsed)))
}

/// Whether a node is a function marked as a test or compiled only for tests.
fn is_test_function(node: Node, parsed: &ParsedSource) -> bool {
    node.kind_name() == "function_item"
        && has_attribute(node, |item| {
            is_cfg_test(item, parsed) || is_test_attribute(item, parsed)
        })
}

/// Whether a node is itself a test module or a test function.
///
/// decision: a test function beside production code is test code like a test module is. A test
/// states the values it expects as literals on purpose: that is what catches a constant that
/// was changed by mistake, so a literal there is not a number in need of a name.
pub fn is_test_scope(node: Node, parsed: &ParsedSource) -> bool {
    is_test_module(node, parsed) || is_test_function(node, parsed)
}

/// Whether a node is, or sits inside, a test module or a test function.
pub fn is_inline_test_code(node: Node, parsed: &ParsedSource) -> bool {
    std::iter::successors(Some(node), |current| current.parent())
        .any(|scope| is_test_scope(scope, parsed))
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    /// The names of the functions of a source that are inline test code.
    fn test_functions(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        walk(parsed.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node)
                    if node.kind_name() == "function_item"
                        && is_inline_test_code(node, &parsed) =>
                {
                    node.child_by_field_name("name")
                        .map(|name| parsed.text_of(name))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_module_named_tests_or_under_cfg_test_is_test_code_and_its_siblings_are_not() {
        let source = "fn production() {}\nmod tests { fn a() {} }\n#[cfg(test)]\nmod checks { fn b() {} }\nmod other { fn c() {} }\n";
        assert_eq!(test_functions(source), ["a", "b"]);
    }

    #[test]
    fn a_function_under_a_test_attribute_is_test_code_through_other_attributes() {
        let source = "#[test]\n#[ignore]\nfn a() {}\n#[tokio::test]\nasync fn b() {}\n#[cfg(test)]\nfn c() {}\n#[inline]\nfn d() {}\n";
        assert_eq!(test_functions(source), ["a", "b", "c"]);
    }

    #[test]
    fn a_comment_between_an_attribute_and_its_item_does_not_separate_them() {
        let source = "#[cfg(test)]\n// helpers\nmod checks { fn a() {} }\n#[test]\n/// Documented.\n#[ignore]\n/* why */\nfn b() {}\n#[test]\nfn c() {}\n// about d\nfn d() {}\n";
        assert_eq!(test_functions(source), ["a", "b", "c"]);
    }

    #[test]
    fn a_negated_or_compound_configuration_is_not_test_only() {
        let source = "#[cfg(not(test))]\nmod a { fn x() {} }\n#[cfg(feature = \"test\")]\nmod b { fn y() {} }\n#[cfg(all(test, unix))]\nmod c { fn z() {} }\n";
        assert_eq!(test_functions(source), Vec::<String>::new());
    }
}
