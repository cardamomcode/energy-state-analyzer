//! # Magic number
//!
//! Reports numeric literals that nothing names. A literal is exempt when its value is on the
//! allowlist, when the grammar uses it structurally, when it defines a named constant, when it is
//! a subscript, or when it is a parameter's default value. Test files are left out unless the run
//! includes them.

use esa_grammars::Node;

use super::callables::has_callable_view;
use super::test_code::TestCode;
use crate::analyze::Document;
use crate::number::literal_value;
use crate::traversal::{Step, children, has_kind, walk};
use crate::violation::{Rule, Severity, Violation};

const MINUS: &str = "-";

/// Whether an assignment binds a name at module level: directly in the module, or directly in an
/// export statement of the module.
///
/// invariant: `None` means the assignment is neither, and the search for a constant context goes
/// on above it.
fn binds_at_module_level(document: &Document, assignment: Node) -> Option<bool> {
    let kinds = &document.language.kinds;
    let owner = match assignment.parent() {
        Some(statement) if has_kind(statement, kinds.expression_statement) => statement.parent(),
        other => other,
    }?;
    if has_kind(owner, kinds.module) {
        let inside_callable = std::iter::successors(assignment.parent(), Node::parent)
            .any(|above| has_callable_view(document, above));
        Some(!inside_callable)
    } else if has_kind(owner, kinds.export_statement) {
        Some(
            owner
                .parent()
                .is_some_and(|above| has_kind(above, kinds.module)),
        )
    } else {
        None
    }
}

/// Whether a literal defines a named constant: it sits in what the adapter marks as an explicit
/// constant, or in a module-level assignment.
///
/// decision: the search stops at the nearest enclosing callable. A module-bound lambda names the
/// callable, not the literals computed when its body runs.
fn is_in_constant_context(document: &Document, literal: Node) -> bool {
    let language = document.language;
    for above in std::iter::successors(Some(literal), Node::parent) {
        if has_callable_view(document, above) {
            return false;
        }
        if (language.is_explicit_constant)(above, document.parsed) {
            return true;
        }
        if has_kind(above, language.kinds.assignment)
            && let Some(at_module_level) = binds_at_module_level(document, above)
        {
            return at_module_level;
        }
    }
    false
}

/// The literal's value with a unary minus applied, when its parent is exactly the sign and the
/// literal.
fn signed_value(document: &Document, literal: Node, value: f64) -> f64 {
    let negated = literal
        .parent()
        .is_some_and(|parent| match children(parent).as_slice() {
            [sign, _] => document.parsed.text_of(*sign) == MINUS,
            _ => false,
        });
    if negated { -value } else { value }
}

/// The finding for one numeric literal, or `None` when it is exempt or its text is not a number
/// `literal_value` reads.
///
/// decision: every literal is read as a float, because some grammars use one node kind for
/// integers and floats; reading 1.08 as an integer would make it the allowlisted 1.
fn finding(document: &Document, literal: Node) -> Option<Violation> {
    let language = document.language;
    let text = (language.numeric_literal_text)(literal, document.parsed);
    let value = signed_value(document, literal, literal_value(&text)?);

    let exempt = document.options.magic_number.allowlist.contains(&value)
        || (language.is_structural_number)(literal, document.parsed)
        || is_in_constant_context(document, literal)
        || literal
            .parent()
            .is_some_and(|parent| language.subscript_kinds.contains(&parent.kind()))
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
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if test_code.exempts_scope(document, node) {
            steps.skip_children();
        } else if kinds.number_literals.contains(&node.kind()) {
            steps.skip_children();
            findings.extend(finding(document, node));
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
