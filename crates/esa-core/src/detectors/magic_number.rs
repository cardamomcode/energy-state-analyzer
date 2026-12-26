//! # Magic number
//!
//! Reports numeric literals that nothing names. A literal is exempt when its value is on the
//! allowlist, when the grammar uses it structurally, when it defines a named constant, when it is
//! a subscript, or when it is a parameter's default value. Test files are left out unless the run
//! includes them.

use esa_grammars::{Node, NodeKind};

use super::callables::has_callable_view;
use super::test_code::TestCode;
use crate::analyze::Document;
use crate::number::literal_value;
use crate::traversal::{Step, children, has_kind, walk};
use crate::violation::{Rule, Severity, Violation};

const MINUS: &str = "-";

/// What a node and the nodes around it say about a literal in it.
#[derive(Debug, Clone, Copy, Default)]
struct Context {
    /// Whether a literal here defines a named constant.
    names_literals: bool,
    /// Whether a callable encloses this place.
    inside_callable: bool,
}

/// The contexts of the nodes above where a walk stands, the root first.
///
/// decision: a context is worked out when a literal asks for it and kept while its node stays
/// above the walk, so a file without literals asks the adapter nothing.
/// invariant: the contexts are those of the first of the walk's ancestors, in the same order.
/// The caller forgets the ones past the ancestors after every step that leaves a node.
#[derive(Default)]
struct Contexts(Vec<Context>);

impl Contexts {
    /// Keep the contexts of at most the first `depth` ancestors.
    fn forget_below(&mut self, depth: usize) {
        self.0.truncate(depth);
    }

    /// The context of a node whose ancestors are `above`, the root first.
    fn of(&mut self, document: &Document, node: Node, above: &[Node]) -> Context {
        while self.0.len() < above.len() {
            let around = self.0.last().copied().unwrap_or_default();
            let (ancestor, beyond) = above[..=self.0.len()]
                .split_last()
                .expect("the range holds a node");
            self.0.push(context_of(document, *ancestor, beyond, around));
        }
        let around = self.0.last().copied().unwrap_or_default();
        context_of(document, node, above, around)
    }
}

/// Whether an assignment binds a name at module level: directly in the module, or directly in an
/// export statement of the module. `above` holds the nodes around the assignment, the root first.
///
/// invariant: `None` means the assignment is neither, and the context around it stands.
fn binds_at_module_level(
    document: &Document,
    above: &[Node],
    inside_callable: bool,
) -> Option<bool> {
    let kinds = &document.language.kinds;
    let (owner, beyond) = match above.split_last()? {
        (statement, beyond) if has_kind(*statement, kinds.expression_statement) => {
            beyond.split_last()?
        }
        other => other,
    };
    if has_kind(*owner, kinds.module) {
        Some(!inside_callable)
    } else if has_kind(*owner, kinds.export_statement) {
        Some(
            beyond
                .last()
                .is_some_and(|outer| has_kind(*outer, kinds.module)),
        )
    } else {
        None
    }
}

/// The context of a node, from the context around it and the nodes above it, the root first. A
/// literal defines a named constant when it sits in what the adapter marks as an explicit
/// constant, or in a module-level assignment.
///
/// decision: the nearest enclosing callable ends a constant. A module-bound lambda names the
/// callable, not the literals computed when its body runs.
fn context_of(document: &Document, node: Node, above: &[Node], around: Context) -> Context {
    let language = document.language;
    if has_callable_view(document, node) {
        return Context {
            names_literals: false,
            inside_callable: true,
        };
    }
    let named = if (language.is_explicit_constant)(node, document.parsed) {
        Some(true)
    } else if has_kind(node, language.kinds.assignment) {
        binds_at_module_level(document, above, around.inside_callable)
    } else {
        None
    };
    Context {
        names_literals: named.unwrap_or(around.names_literals),
        ..around
    }
}

/// The literal's value with a unary minus applied, when its parent is exactly the sign and the
/// literal.
fn signed_value(document: &Document, parent: Option<Node>, value: f64) -> f64 {
    let negated = parent.is_some_and(|parent| match children(parent).as_slice() {
        [sign, _] => document.parsed.text_of(*sign) == MINUS,
        _ => false,
    });
    if negated { -value } else { value }
}

/// The finding for the numeric literal a walk stands at, or `None` when it is exempt or its text
/// is not a number `literal_value` reads.
///
/// decision: every literal is read as a float, because some grammars use one node kind for
/// integers and floats; reading 1.08 as an integer would make it the allowlisted 1.
fn finding(
    document: &Document,
    literal: Node,
    above: &[Node],
    contexts: &mut Contexts,
) -> Option<Violation> {
    let language = document.language;
    let text = (language.numeric_literal_text)(literal, document.parsed);
    let parent = above.last().copied();
    let value = signed_value(document, parent, literal_value(&text)?);

    let exempt = document.options.magic_number.allowlist.contains(&value)
        || (language.is_structural_number)(literal, document.parsed)
        || contexts.of(document, literal, above).names_literals
        || parent.is_some_and(|parent| language.subscript_kinds.contains(&parent.kind_name()))
        || (language.is_default_parameter_value)(literal);
    (!exempt).then(|| {
        Violation::new(
            Rule::Magic,
            Severity::Low,
            document.parsed.start_of(literal),
            format!(
                "Magic number: {}. Consider extracting to {}.",
                document.parsed.text_of(literal),
                language.constant_advice
            ),
        )
    })
}

/// Report every numeric literal that is not exempt, in source order, at low severity.
///
/// invariant: a literal is evaluated once and its children are not visited — in some grammars
/// they are fragments of the same value, not values of their own.
/// invariant: a test file yields nothing unless the options include test files, and no file
/// yields anything when numbers are switched off.
pub fn magic_number(document: &Document) -> Vec<Violation> {
    let options = &document.options.magic_number;
    let test_code = TestCode::new(options.include_test_files);
    if !options.enabled || test_code.exempts_file(document) {
        return Vec::new();
    }
    let kinds = &document.language.kinds;
    let mut findings = Vec::new();
    let mut contexts = Contexts::default();
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else {
            contexts.forget_below(steps.ancestors().len());
            continue;
        };
        if test_code.exempts_scope(document, node) {
            steps.skip_children();
        } else if kinds.number_literals.contains(&node.kind_name()) {
            steps.skip_children();
            findings.extend(finding(document, node, steps.ancestors(), &mut contexts));
        }
    }
    findings
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{python_findings, python_findings_in};
    use crate::options::Options;

    /// The literals reported for Python source, by their text.
    fn reported(source: &str) -> Vec<String> {
        python_findings(magic_number, source, &Options::default())
            .into_iter()
            .map(|finding| {
                finding.message["Magic number: ".len()..]
                    .split(". Consider")
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn a_literal_in_a_function_body_is_reported_at_its_position() {
        let found = python_findings(
            magic_number,
            "def f(x):\n    return x * 42\n",
            &Options::default(),
        );

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 15, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Magic number: 42. Consider extracting to a module-level UPPER_CASE constant."
        );
    }

    #[test]
    fn allowlisted_values_are_exempt_and_a_minus_sign_is_part_of_the_value() {
        assert_eq!(
            reported("def f(x):\n    return x + 0 + 1 + 2 + -1 + 1.0 + -2 + 3\n"),
            ["2", "3"]
        );
    }

    #[test]
    fn a_module_level_assignment_names_its_literals_at_any_depth() {
        assert_eq!(
            reported("LIMIT = 30\nSIZES = [10, (20, 40)]\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_constant_names_only_its_own_literals_and_not_those_of_what_follows_it() {
        let source = "SIZES = [10, 20]\ndef f():\n    return 30 + g(40)\nLIMIT = 50\ndef g(x):\n    return x * 60\n";
        assert_eq!(reported(source), ["30", "40", "60"]);
    }

    #[test]
    fn an_assignment_inside_a_callable_or_class_does_not() {
        assert_eq!(
            reported("def f():\n    limit = 30\nclass C:\n    size = 40\n"),
            ["30", "40"]
        );
    }

    #[test]
    fn a_lambda_bound_at_module_level_does_not_name_the_literals_in_its_body() {
        assert_eq!(reported("scale = lambda x: x * 12\n"), ["12"]);
    }

    #[test]
    fn subscripts_and_default_parameter_values_are_exempt() {
        assert_eq!(
            reported("def f(row, a=10, b: int = 20):\n    return row[5] + row[a + 7]\n"),
            ["7"]
        );
    }

    #[test]
    fn the_members_of_an_aliased_literal_type_are_exempt_but_an_inline_one_is_not() {
        let source = "def f():\n    type Arity = Literal[4]\n    x: Literal[6] = g()\n";
        assert_eq!(reported(source), ["6"]);
    }

    #[test]
    fn the_value_of_an_enum_member_is_named_by_the_member() {
        let source = "class A(IntFlag):\n    X = 1 << 30\nclass B(enum.StrEnum, metaclass=M):\n    Y: int = 40\n";
        assert_eq!(reported(source), Vec::<String>::new());
    }

    #[test]
    fn other_numbers_in_an_enum_and_unrecognized_bases_are_reported() {
        let source = "class A(Enum):\n    def f(self):\n        size = 30\nclass B(ProjectEnum):\n    X = 40\n";
        assert_eq!(reported(source), ["30", "40"]);
    }

    #[test]
    fn a_name_an_enum_does_not_make_a_member_names_nothing() {
        let source = "class A(Enum):\n    _ignore_ = 60\n    __hash_seed__ = 70\n    __private = 80\n    _X = 90\n    Y, Z = 40, 50\n";
        assert_eq!(reported(source), ["60", "70", "80"]);
    }

    #[test]
    fn a_literal_is_evaluated_in_any_radix_and_with_separators_or_a_suffix() {
        assert_eq!(
            reported("def f():\n    return 0x1F + 1_000 + 3j + 0b11 + 9\n"),
            ["0x1F", "1_000", "3j", "0b11", "9"]
        );
        assert_eq!(
            reported("def f():\n    return 0x00 + 0b1 + 0o2 + 1_0\n"),
            ["1_0"],
            "the allowlist holds values, not spellings"
        );
    }

    #[test]
    fn the_allowlist_comes_from_the_options() {
        let mut options = Options::default();
        options.magic_number.allowlist.push(42.0);

        assert!(
            python_findings(magic_number, "def f(x):\n    return x * 42\n", &options).is_empty()
        );
    }

    #[test]
    fn a_test_file_is_skipped_unless_test_files_are_included() {
        let source = "def f(x):\n    return x * 42\n";
        let mut options = Options::default();
        assert!(python_findings_in("tests/pricing.py", magic_number, source, &options).is_empty());

        options.magic_number.include_test_files = true;
        assert_eq!(
            python_findings_in("tests/pricing.py", magic_number, source, &options).len(),
            1
        );
    }

    #[test]
    fn nothing_is_reported_when_numbers_are_switched_off() {
        let mut options = Options::default();
        options.magic_number.enabled = false;

        assert!(
            python_findings(magic_number, "def f(x):\n    return x * 42\n", &options).is_empty()
        );
    }
}
