//! # Magic string
//!
//! Reports string contents that a file compares or keys against repeatedly without naming them. A
//! string counts where it decides something: as an operand of an equality, a member of a literal
//! collection tested with `in`, a subscript key, a case pattern, or the key of a `get` lookup.
//! Test files are left out unless the run includes them.

use std::sync::LazyLock;

use esa_grammars::{Node, NodeKind, ParsedSource};
use regex::Regex;

use super::test_code::TestCode;
use crate::analyze::Document;
use crate::grouping::group_in_order;
use crate::languages::{CasePatternSyntax, KeyLookupSyntax};
use crate::text::{utf16_length, without_delimiters};
use crate::traversal::{Step, code_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// The one receiver method whose string argument counts as a key lookup.
///
/// decision: only `get` — insert, remove, and contains-style names are less uniformly
/// map-specific across libraries, and each extra name widens false positives.
const KEY_LOOKUP_METHOD: &str = "get";
/// How many ancestors up a comparison may sit from its literal operand.
///
/// decision: three, because adapters unwrap literal operands — some grammars wrap a literal in a
/// constant node or nest it in a call's arguments. Operands are matched by node identity, so the
/// wider search cannot match an unrelated comparison.
const COMPARISON_ANCESTORS: usize = 3;
/// Contents this short are never reported: a one-character string is punctuation, not a key.
const LONGEST_EXEMPT_CONTENT: usize = 1;

/// Spellings that read as a key, such as `type`, `content-type`, or `user.id`.
///
/// decision: a `get` call may also receive a URL, a path, or prose (`client.get("https://…")`), so
/// only identifier-like spellings count as key lookups.
static KEY_LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_.-]*$").expect("the pattern is valid"));

fn is_equality_operand(document: &Document, literal: Node, above: &[Node]) -> bool {
    above
        .iter()
        .rev()
        .take(COMPARISON_ANCESTORS)
        .any(|candidate| {
            (document.language.equality_comparisons)(*candidate, document.parsed)
                .iter()
                .any(|comparison| comparison.left == literal || comparison.right == literal)
        })
}

/// Whether the literal's grandparent tests membership in a collection holding this content.
fn is_membership_value(document: &Document, above: &[Node], content: &str) -> bool {
    above.iter().rev().nth(1).is_some_and(|container| {
        (document.language.membership_comparisons)(*container, document.parsed)
            .iter()
            .any(|comparison| comparison.values.iter().any(|value| value == content))
    })
}

/// Whether the string in this subscript names a type: every node from the subscript up to a type
/// annotation builds a type, and the subscript's arguments are not values.
///
/// invariant: `above` ends with the subscript that holds the string.
fn names_a_type(document: &Document, above: &[Node]) -> bool {
    let syntax = &document.language.type_annotations;
    let holds_values = above
        .last()
        .is_some_and(|subscript| (syntax.holds_values)(*subscript, document.parsed));
    let reached = above
        .iter()
        .rev()
        .map(|ancestor| ancestor.kind_name())
        .find(|kind| !syntax.wrappers.contains(kind));
    !holds_values && reached.is_some_and(|kind| syntax.annotations.contains(&kind))
}

/// Whether the literal is the key of a subscript that reads a value.
///
/// decision: a subscript that applies a type inside a type annotation does not count. There a
/// string names a type ahead of its definition, as in Python's `Union[Node, "Tree[T]"]`, and
/// repeating an annotation repeats a type, not a key.
/// decision: a value still counts inside an annotation. `Literal["raw"]` lists a value of a fixed
/// set, and `Annotated[Db, Depends(settings["primary"])]` reads a key in a call.
fn is_subscript_key(document: &Document, above: &[Node]) -> bool {
    let language = document.language;
    let keys_a_subscript = above
        .last()
        .is_some_and(|parent| language.subscript_kinds.contains(&parent.kind_name()));
    keys_a_subscript && !names_a_type(document, above)
}

/// Whether the literal sits in the pattern of a match or switch arm, reached by climbing only
/// through the grammar's pattern wrappers.
fn is_case_pattern(
    syntax: &CasePatternSyntax,
    literal: Node,
    above: &[Node],
    parsed: &ParsedSource,
) -> bool {
    let mut child = literal;
    for parent in above.iter().rev().copied() {
        if !syntax.wrappers.contains(&parent.kind_name()) {
            return (syntax.is_pattern_slot)(parent, child, parsed);
        }
        child = parent;
    }
    false
}

/// Whether the literal is the first argument of a receiver `get` call with a key-like content, as
/// in `map.get("key")`. Free function calls, later arguments, and calls with an argument kind the
/// adapter disqualifies never count.
fn is_key_lookup_argument(
    document: &Document,
    syntax: &KeyLookupSyntax,
    literal: Node,
    above: &[Node],
    content: &str,
) -> bool {
    let mut outward = above.iter().rev().copied();
    let item = match syntax.argument_item {
        Some(wrapper_kind) => outward
            .next()
            .filter(|wrapper| wrapper.kind_name() == wrapper_kind),
        None => Some(literal),
    };
    let arguments = item
        .and_then(|_| outward.next())
        .filter(|list| list.kind_name() == syntax.argument_list);
    let call = arguments
        .and_then(|_| outward.next())
        .filter(|call| call.kind_name() == syntax.call);
    let (Some(item), Some(arguments), Some(call)) = (item, arguments, call) else {
        return false;
    };

    let passed = code_children(arguments);
    KEY_LIKE.is_match(content)
        && passed.len() <= syntax.max_arguments
        && !passed.iter().any(|argument| {
            syntax
                .disqualifying_arguments
                .contains(&argument.kind_name())
        })
        && passed.first() == Some(&item)
        && (syntax.method_name)(call, document.parsed).as_deref() == Some(KEY_LOOKUP_METHOD)
}

fn is_decision_point(document: &Document, literal: Node, above: &[Node], content: &str) -> bool {
    let language = document.language;
    is_equality_operand(document, literal, above)
        || is_membership_value(document, above, content)
        || is_subscript_key(document, above)
        || is_case_pattern(&language.case_patterns, literal, above, document.parsed)
        || language
            .key_lookups
            .as_ref()
            .is_some_and(|syntax| is_key_lookup_argument(document, syntax, literal, above, content))
}

/// The content of a string literal that decides something and is not exempt.
///
/// A literal is exempt when it stands alone as a statement (a docstring), when it is a template,
/// when its content is on the allowlist, or when its content is at most one character.
///
/// invariant: `above` holds the nodes around the literal, the root first.
fn decision_string(document: &Document, node: Node, above: &[Node]) -> Option<String> {
    let language = document.language;
    if !language.kinds.string_literals.contains(&node.kind_name()) {
        return None;
    }
    let text = document.parsed.text_of(node);
    let content = without_delimiters(&text).unwrap_or(text);

    let standalone = above
        .last()
        .is_some_and(|parent| Some(parent.kind_name()) == language.kinds.expression_statement);
    let exempt = standalone
        || (language.is_formatted_or_interpolated_string)(node, document.parsed)
        || document.options.magic_string.allowlist.contains(&content)
        || utf16_length(&content) <= LONGEST_EXEMPT_CONTENT;
    (!exempt && is_decision_point(document, node, above, &content)).then_some(content)
}

/// Report each string content that decides something at least `min_duplicates` times in the file,
/// once, at its first occurrence and with its count, at low severity.
///
/// invariant: findings are ordered by first occurrence, and occurrences are counted by exact
/// content.
/// invariant: a test file yields nothing unless the options include test files, and no file
/// yields anything when strings are switched off.
pub fn magic_string(document: &Document) -> Vec<Violation> {
    let options = &document.options.magic_string;
    let test_code = TestCode::new(options.include_test_files);
    if !options.enabled || test_code.exempts_file(document) {
        return Vec::new();
    }

    let mut compared: Vec<(String, Node)> = Vec::new();
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if test_code.exempts_scope(document, node) {
            steps.skip_children();
            continue;
        }
        let Some(content) = decision_string(document, node, steps.ancestors()) else {
            continue;
        };
        compared.push((content, node));
    }

    // Each distinct content with its nodes, in order of first occurrence.
    group_in_order(compared, |(content, _)| content.clone())
        .into_iter()
        .map(|(content, nodes)| (content, nodes[0].1, nodes.len() as i64))
        .filter(|(_, _, count)| *count >= options.min_duplicates)
        .map(|(content, first, count)| {
            Violation::new(
                Rule::Magic,
                Severity::Low,
                document.parsed.start_of(first),
                format!(
                    "Magic string: \"{content}\" is compared/keyed against directly {count} time(s). Consider extracting to {}, or using {} where the strings form a fixed set.",
                    document.language.constant_advice,
                    document.language.closed_set_advice
                ),
            )
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        Reported, cpp_findings, csharp_findings, fsharp_findings, kotlin_findings, python_findings,
        python_findings_in, rust_findings, typescript_findings,
    };
    use crate::options::Options;

    /// The reported contents with their counts and the line of the first occurrence.
    fn reported(source: &str) -> Vec<(String, i64, usize)> {
        python_findings(magic_string, source, &Options::default())
            .into_iter()
            .map(|finding| {
                let content = finding.message.split('"').nth(1).unwrap().to_owned();
                (content, finding.stated_count(), finding.line)
            })
            .collect()
    }

    fn contents(source: &str) -> Vec<String> {
        reported(source)
            .into_iter()
            .map(|(content, _, _)| content)
            .collect()
    }

    /// One language's findings for its source.
    type Finder = fn(fn(&Document) -> Vec<Violation>, &str, &Options) -> Vec<Reported>;

    #[test]
    fn every_spelling_of_a_string_is_the_same_string_and_a_template_is_none() {
        let sources: [(Finder, &str); 9] = [
            (
                rust_findings,
                "fn f(s: &str) -> bool { s == r#\"on\"# || s == \"on\" }",
            ),
            (
                csharp_findings,
                "class C { bool F(string s) => s == @\"on\" || s == \"on\"; }",
            ),
            (
                csharp_findings,
                "class C { bool F(string s) => s == \"\"\"on\"\"\" || s == \"on\"; }",
            ),
            (fsharp_findings, "let f s = s = @\"on\" || s = \"on\"\n"),
            (
                fsharp_findings,
                "let f s = s = \"\"\"on\"\"\" || s = \"on\"\n",
            ),
            (
                kotlin_findings,
                "fun f(s: String) = s == \"\"\"on\"\"\" || s == \"on\"\n",
            ),
            (
                cpp_findings,
                "bool f(S s) { return s == L\"on\" || s == \"on\"; }",
            ),
            (
                cpp_findings,
                "bool f(S s) { return s == R\"x(on)x\" || s == \"on\"; }",
            ),
            (
                typescript_findings,
                "const f = (s: string) => s === `on` || s === \"on\";",
            ),
        ];
        for (findings, source) in sources {
            let found = findings(magic_string, source, &Options::default());
            let counts: Vec<i64> = found.iter().map(Reported::stated_count).collect();
            assert_eq!(counts, [2], "{source}");
        }

        let templates: [(Finder, &str); 3] = [
            (fsharp_findings, "let f s = s = $\"on\" || s = $\"on\"\n"),
            (
                kotlin_findings,
                "fun f(s: String, n: String) = s == \"\"\"on $n\"\"\" || s == \"\"\"on $n\"\"\"\n",
            ),
            (
                typescript_findings,
                "const f = (s: string, n: string) => s === `on ${n}` || s === `on ${n}`;",
            ),
        ];
        for (findings, source) in templates {
            let found = findings(magic_string, source, &Options::default());
            assert!(found.is_empty(), "{source}");
        }
    }

    #[test]
    fn a_string_compared_twice_is_reported_once_at_its_first_occurrence() {
        let source = "def f(s):\n    if s == \"open\":\n        pass\n    return \"open\" != s\n";
        let found = python_findings(magic_string, source, &Options::default());

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 12, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Magic string: \"open\" is compared/keyed against directly 2 time(s). Consider extracting to a module-level UPPER_CASE constant, or using an Enum or Literal type where the strings form a fixed set."
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_single_use_and_a_string_that_decides_nothing_are_not_reported() {
        assert!(
            contents("def f(s):\n    print(\"open\", \"open\")\n    return s == \"open\"\n")
                .is_empty()
        );
    }

    #[test]
    fn membership_subscripts_case_patterns_and_get_keys_all_count() {
        let source = "def f(s, d):\n    if s in (\"kind\", \"other\"):\n        pass\n    d[\"kind\"]\n    match s:\n        case \"kind\" | \"other\":\n            pass\n    return d.get(\"kind\", 0)\n";
        assert_eq!(
            reported(source),
            [("kind".to_owned(), 4, 1), ("other".to_owned(), 2, 1)]
        );
    }

    #[test]
    fn a_string_that_names_a_type_in_an_annotation_is_not_a_subscript_key() {
        let source = "def f(a: Box[\"Tree[T]\"]) -> Callable[[Box[\"Tree[T]\"]], Box[\"Tree[T]\"]]:\n    b: Callable[[Box[\"Tree[T]\"]], None] = a\n    return b\n";
        assert!(contents(source).is_empty());
    }

    #[test]
    fn a_literal_type_value_in_an_annotation_is_still_a_subscript_key() {
        let source = "def f(a: Callable[[Literal[\"raw\"]], None], b: int | typing.Literal[\"raw\", \"hex\"]) -> None:\n    pass\n";
        assert_eq!(reported(source), [("raw".to_owned(), 2, 0)]);
    }

    #[test]
    fn a_key_read_in_a_call_inside_an_annotation_is_still_a_subscript_key() {
        let source = "def f(a: Annotated[Db, Depends(settings[\"primary\"])], b: Annotated[Db, Depends(settings[\"primary\"])]):\n    pass\n";
        assert_eq!(contents(source), ["primary"]);
    }

    #[test]
    fn a_membership_collection_with_a_non_string_or_a_not_in_test_does_not_count() {
        assert!(
            contents(
                "def f(s):\n    return s in (\"aa\", 1) or s in (\"aa\", 2) or s not in (\"aa\",)\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_get_call_counts_only_for_a_key_like_first_argument_of_a_method() {
        let keyed = "def f(d):\n    return d.get(\"user.id\") or d.get(\"user.id\", None)\n";
        let not_keys = "def f(c, get):\n    c.get(\"/api/x\")\n    c.get(\"/api/x\")\n    get(\"name\")\n    get(\"name\")\n    c.get(1, \"late\")\n    c.get(2, \"late\")\n    c.get(\"kw\", default=1)\n    c.get(\"kw\", default=1)\n";

        assert_eq!(contents(keyed), ["user.id"]);
        assert!(contents(not_keys).is_empty());
    }

    #[test]
    fn templates_allowlisted_contents_and_single_characters_are_exempt() {
        let source = "def f(s, n):\n    a = s == \"utf-8\" or s == \"utf-8\"\n    b = s == \",\" or s == \",\"\n    c = s == f\"{n}x\" or s == f\"{n}x\"\n    d = s == \"%s!\" % n or s == \"%s!\" % n\n    return s == \"{}!\".format(n) or s == \"{}!\".format(n)\n";
        assert!(contents(source).is_empty());
    }

    #[test]
    fn a_chained_comparison_counts_each_string_operand() {
        assert_eq!(
            contents("def f(a, b):\n    return a == \"mid\" != b or \"mid\" == a\n"),
            ["mid"]
        );
    }

    #[test]
    fn the_threshold_and_allowlist_come_from_the_options() {
        let source = "def f(s):\n    return s == \"once\" or s == \"twice\" or s == \"twice\"\n";
        let mut options = Options::default();
        options.magic_string.min_duplicates = 1;
        options.magic_string.allowlist.push("twice".to_owned());

        let found = python_findings(magic_string, source, &options);
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("\"once\""));
    }

    #[test]
    fn a_test_file_is_skipped_unless_test_files_are_included() {
        let source = "def f(s):\n    return s == \"open\" or s == \"open\"\n";
        let mut options = Options::default();
        assert!(python_findings_in("test_state.py", magic_string, source, &options).is_empty());

        options.magic_string.include_test_files = true;
        assert_eq!(
            python_findings_in("test_state.py", magic_string, source, &options).len(),
            1
        );
    }

    #[test]
    fn nothing_is_reported_when_strings_are_switched_off() {
        let source = "def f(c):\n    return c[\"name\"] + c[\"name\"] + c[\"name\"]\n";
        let mut options = Options::default();
        assert!(!python_findings(magic_string, source, &options).is_empty());

        options.magic_string.enabled = false;
        assert!(python_findings(magic_string, source, &options).is_empty());
    }
}
