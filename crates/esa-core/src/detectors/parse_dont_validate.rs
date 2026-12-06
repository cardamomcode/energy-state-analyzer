//! # Parse, don't validate
//!
//! Reports a function that checks a parameter and then discards what the check established: it
//! returns the parameter unchanged, returns nothing, or returns only a boolean. Callers must then
//! remember the property instead of receiving a type that carries it.

use esa_grammars::Node;

use crate::analyze::Document;
use crate::languages::{
    FunctionHead, GuardedValidation, IdentityReturnPolicy, LanguageAdapter, ValidationSuccess,
};
use crate::traversal::{Step, children, named_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// Return type spellings that mean "no value".
const NO_VALUE_TYPES: [&str; 5] = ["None", "unit", "Unit", "void", "undefined"];
/// Spellings of a null literal across the supported languages.
const NULL_LITERALS: [&str; 4] = ["null", "None", "nil", "nullptr"];
/// Operators that compare with a null literal.
const NULL_EQUALITY_OPERATORS: [&str; 4] = ["==", "===", "is", "="];

/// One parameter: its name, and its type annotation when it has one.
struct Parameter {
    name: String,
    annotation: Option<String>,
}

/// The first node of `kind` that is a direct child of `root` or, failing that, of a descendant,
/// trying descendants in source order.
///
/// decision: direct children are tried before descending, because a grammar may place the
/// parameters one level below the definition while most have them directly under it.
fn parameters_node<'tree>(root: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    walk(root).find_map(|step| match step {
        Step::Enter(node) => children(node)
            .into_iter()
            .find(|child| child.kind() == kind),
        Step::Leave(_) => None,
    })
}

/// The parameters of a function head. A parameter the adapter cannot split into name and type is
/// named by its whole text.
fn parameters(document: &Document, head: &FunctionHead) -> Vec<Parameter> {
    let language = document.language;
    let Some(container) = language
        .kinds
        .parameters
        .and_then(|kind| parameters_node(head.parameters_root, kind))
    else {
        return Vec::new();
    };
    named_children(container)
        .into_iter()
        .map(
            |node| match (language.typed_parameter)(node, document.parsed) {
                Some(typed) => Parameter {
                    name: typed.name,
                    annotation: Some(typed.type_name),
                },
                None => Parameter {
                    name: document.parsed.text_of(node),
                    annotation: None,
                },
            },
        )
        .collect()
}

fn refers_to(document: &Document, node: Node, name: &str) -> bool {
    document
        .language
        .variable_reference_kinds
        .contains(&node.kind())
        && document.parsed.text_of(node) == name
}

/// Whether a condition directly compares the parameter with a null literal.
///
/// decision: the parameter, a null literal, and a null-equality operator must be children of the
/// one condition node. A call such as `value.isNull()` is an opaque predicate, not narrowing the
/// compiler enforces.
fn rejects_null(document: &Document, name: &str, condition: Node) -> bool {
    let parts = children(condition);
    let has_text_in = |spellings: &[&str]| {
        parts
            .iter()
            .any(|part| spellings.contains(&document.parsed.text_of(*part).as_str()))
    };
    parts.iter().any(|part| refers_to(document, *part, name))
        && has_text_in(&NULL_LITERALS)
        && has_text_in(&NULL_EQUALITY_OPERATORS)
}

/// Whether the function's success result discards what the guard established about `parameter`.
///
/// tradeoff: a statement-form identity return needs a type annotation to count, which misses
/// untyped validators but keeps ordinary pass-through functions quiet.
/// decision: the null-rejection exception applies to identity returns only, where the returned
/// value can itself carry the language's narrowing. A boolean result never carries the checked
/// value across the call, so a plain is-not-null validator remains a finding.
fn discards_check(
    document: &Document,
    validation: &GuardedValidation,
    parameter: &Parameter,
    return_type: Option<&str>,
) -> bool {
    match validation.success {
        ValidationSuccess::NoValue => {
            return_type.is_none_or(|spelled| NO_VALUE_TYPES.contains(&spelled))
        }
        ValidationSuccess::BareBoolean(_) => true,
        ValidationSuccess::UnchangedInput(value) => {
            let annotated_alike = match validation.identity_return_policy {
                IdentityReturnPolicy::AcceptUntypedParameter => true,
                IdentityReturnPolicy::RequireParameterAnnotation => parameter
                    .annotation
                    .as_deref()
                    .is_some_and(|expected| return_type.is_none_or(|spelled| spelled == expected)),
            };
            refers_to(document, value, &parameter.name)
                && annotated_alike
                && !rejects_null(document, &parameter.name, validation.condition)
        }
    }
}

/// The first parameter the guard's condition mentions whose check the success result discards.
fn checked_parameter(
    document: &Document,
    head: &FunctionHead,
    validation: &GuardedValidation,
) -> Option<Parameter> {
    let mentioned: Vec<Node> = walk(validation.condition)
        .filter_map(|step| match step {
            Step::Enter(node) => Some(node),
            Step::Leave(_) => None,
        })
        .collect();
    let return_type = (document.language.return_type)(head.parameters_root, document.parsed);
    parameters(document, head).into_iter().find(|parameter| {
        mentioned
            .iter()
            .any(|node| refers_to(document, *node, &parameter.name))
            && discards_check(document, validation, parameter, return_type.as_deref())
    })
}

fn outcome(success: &ValidationSuccess) -> &'static str {
    match success {
        ValidationSuccess::NoValue => "success returns no useful value",
        ValidationSuccess::UnchangedInput(_) => "returned unchanged",
        ValidationSuccess::BareBoolean(_) => "success returns only a boolean",
    }
}

fn finding(document: &Document, head: &FunctionHead) -> Option<Violation> {
    let validation = (document.language.guarded_validation)(head, document.parsed)?;
    let parameter = checked_parameter(document, head, &validation)?;
    let start = document.parsed.start_of(validation.anchor);
    Some(Violation {
        line: start.line,
        column: start.column,
        rule: Rule::ParseDontValidate,
        severity: Severity::Low,
        message: format!(
            "Parse, don't validate: '{}' is checked but {}. Consider returning a domain type that preserves the checked property instead of requiring callers to remember it.",
            parameter.name,
            outcome(&validation.success)
        ),
        hotspots: Vec::new(),
    })
}

fn function_heads<'tree>(
    language: &LanguageAdapter,
    node: Node<'tree>,
) -> Vec<FunctionHead<'tree>> {
    if node.is_named() && (language.is_function_definition)(node) {
        (language.function_heads)(node)
    } else {
        Vec::new()
    }
}

/// Report every named function that is a check-only validator, at its guard and at low severity,
/// in source order of the functions.
///
/// invariant: domain construction and ordinary computation are never reported — only a body that
/// is a rejecting guard and at most a return.
pub fn parse_dont_validate(document: &Document) -> Vec<Violation> {
    walk(document.parsed.tree().root_node())
        .filter_map(|step| match step {
            Step::Enter(node) => Some(function_heads(document.language, node)),
            Step::Leave(_) => None,
        })
        .flatten()
        .filter_map(|head| finding(document, &head))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::python_findings;
    use crate::options::Options;

    /// The findings as `(line, parameter, outcome)`.
    fn reported(source: &str) -> Vec<(usize, String, String)> {
        python_findings(parse_dont_validate, source, &Options::default())
            .into_iter()
            .map(|finding| {
                let parameter = finding.message.split('\'').nth(2).unwrap().to_owned();
                let outcome = finding
                    .message
                    .split("checked but ")
                    .nth(1)
                    .unwrap()
                    .split('.')
                    .next()
                    .unwrap()
                    .to_owned();
                (finding.line, parameter, outcome)
            })
            .collect()
    }

    fn outcomes(source: &str) -> Vec<String> {
        reported(source)
            .into_iter()
            .map(|(_, _, outcome)| outcome)
            .collect()
    }

    #[test]
    fn a_guard_without_a_result_is_reported_at_the_guard() {
        let source = "def check(amount):\n    \"\"\"Doc.\"\"\"\n    if amount < 0:\n        raise ValueError()\n";
        let found = python_findings(parse_dont_validate, source, &Options::default());

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (2, 4, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Parse, don't validate: 'amount' is checked but success returns no useful value. Consider returning a domain type that preserves the checked property instead of requiring callers to remember it."
        );
    }

    #[test]
    fn returning_none_explicitly_is_also_no_value_unless_a_return_type_says_otherwise() {
        let guard = "    if amount < 0:\n        raise ValueError()\n    return None\n";
        assert_eq!(
            outcomes(&format!("def check(amount):\n{guard}")),
            ["success returns no useful value"]
        );
        assert_eq!(
            outcomes(&format!("def check(amount) -> None:\n{guard}")),
            ["success returns no useful value"]
        );
        assert!(outcomes(&format!("def check(amount) -> Money:\n{guard}")).is_empty());
    }

    #[test]
    fn an_identity_return_needs_an_annotation_matching_the_return_type() {
        let body = "    if amount < 0:\n        raise ValueError()\n    return amount\n";
        assert_eq!(
            outcomes(&format!("def check(amount: int) -> int:\n{body}")),
            ["returned unchanged"]
        );
        assert_eq!(
            outcomes(&format!("def check(amount: int):\n{body}")),
            ["returned unchanged"]
        );
        assert!(outcomes(&format!("def check(amount):\n{body}")).is_empty());
        assert!(outcomes(&format!("def check(amount: int) -> Positive:\n{body}")).is_empty());
    }

    #[test]
    fn rejecting_none_and_returning_the_value_is_narrowing_not_a_leak() {
        let source = "def check(value: int) -> int:\n    if value is None:\n        raise ValueError()\n    return value\n";
        assert!(reported(source).is_empty());
    }

    #[test]
    fn a_boolean_verdict_is_reported_for_either_rejection_style() {
        let raising =
            "def ok(pw):\n    if len(pw) < 8:\n        raise ValueError()\n    return True\n";
        let returning = "def ok(pw):\n    if len(pw) < 8:\n        return False\n    return True\n";

        assert_eq!(outcomes(raising), ["success returns only a boolean"]);
        assert_eq!(outcomes(returning), ["success returns only a boolean"]);
    }

    #[test]
    fn a_type_guard_return_annotation_preserves_the_check() {
        let source = "def ok(pw) -> TypeGuard[str]:\n    if len(pw) < 8:\n        return False\n    return True\n";
        assert!(reported(source).is_empty());
    }

    #[test]
    fn other_work_an_alternative_or_an_unmentioned_parameter_is_not_a_validator() {
        let other_work = "def f(a):\n    log(a)\n    if a < 0:\n        raise ValueError()\n";
        let alternative =
            "def f(a):\n    if a < 0:\n        raise ValueError()\n    else:\n        pass\n";
        let unmentioned = "def f(a):\n    if limit() < 0:\n        raise ValueError()\n";
        let not_rejecting = "def f(a):\n    if a < 0:\n        a = 0\n";

        for source in [other_work, alternative, unmentioned, not_rejecting] {
            assert!(reported(source).is_empty(), "{source}");
        }
    }

    #[test]
    fn the_first_mentioned_parameter_is_named() {
        let source = "def f(a, b):\n    if b < a:\n        raise ValueError()\n";
        assert_eq!(
            reported(source),
            [(
                1,
                "a".to_owned(),
                "success returns no useful value".to_owned()
            )]
        );
    }
}
