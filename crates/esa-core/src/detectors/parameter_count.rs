//! # Parameter count
//!
//! Reports callables, named or anonymous, with more explicit parameters than the configured
//! threshold allows. The adapter decides what an explicit parameter is.

use super::callables::{Measure, MeasuredRule, callables, finding_above};
use crate::analyze::Document;
use crate::violation::{Rule, Violation};

/// Report every callable whose parameter count exceeds the medium threshold, at the callable's
/// start and not at any one parameter.
pub fn parameter_count(document: &Document) -> Vec<Violation> {
    let rule = MeasuredRule {
        rule: Rule::Parameters,
        thresholds: document.options.parameter_count,
        message: |count, language| {
            format!(
                "Parameter explosion: {count} parameters. {}",
                language.parameter_grouping
            )
        },
    };
    callables(document)
        .into_iter()
        .filter_map(|callable| {
            let count = Measure {
                value: callable.parameters.len() as i64,
                hotspots: Vec::new(),
            };
            finding_above(document, &rule, callable.anchor, count)
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        Reported, python_findings, rust_findings, typescript_findings,
    };
    use crate::options::{Options, Thresholds};
    use crate::violation::Severity;

    fn reported(source: &str) -> Vec<Reported> {
        python_findings(parameter_count, source, &Options::default())
    }

    #[test]
    fn five_parameters_are_allowed_and_six_are_reported_at_the_callable() {
        assert!(reported("def f(a, b, c, d, e):\n    pass\n").is_empty());

        let found = reported("class C:\n    def f(a, b, c, d, e, g):\n        pass\n");
        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 4, Severity::Medium)
        );
        assert_eq!(
            found[0].message,
            "Parameter explosion: 6 parameters. Group related parameters into a frozen dataclass, or split the function."
        );
        assert!(found[0].hotspots.is_empty());
    }

    #[test]
    fn the_advice_names_the_grouping_construct_of_the_files_language() {
        let advice = |found: Vec<Reported>| found[0].message.clone();
        let options = Options::default();

        assert!(
            advice(rust_findings(
                parameter_count,
                "fn f(a: i32, b: i32, c: i32, d: i32, e: i32, g: i32) {}\n",
                &options
            ))
            .ends_with(
                "into a struct, with a builder when fields are optional, or split the function."
            )
        );
        assert!(
            advice(typescript_findings(
                parameter_count,
                "function f(a, b, c, d, e, g) {}\n",
                &options
            ))
            .contains("into an interface")
        );
    }

    #[test]
    fn more_than_eight_parameters_are_high_severity() {
        let found = reported("def f(a, b, c, d, e, g, h, i, j):\n    pass\n");
        assert_eq!((found[0].number(), found[0].severity), (9, Severity::High));
    }

    #[test]
    fn typed_and_default_parameters_and_self_count_but_splats_and_separators_do_not() {
        let source =
            "def f(self, a: int, b=1, c: int = 2, /, d, *, e, *args, **kwargs):\n    pass\n";
        assert_eq!(reported(source)[0].number(), 6);
    }

    #[test]
    fn a_lambda_counts_its_own_parameters() {
        let strict = Options {
            parameter_count: Thresholds { medium: 1, high: 8 },
            ..Options::default()
        };
        let found = python_findings(parameter_count, "g = lambda a, b=1: a\n", &strict);

        assert_eq!(
            found
                .iter()
                .map(|f| (f.column, f.number()))
                .collect::<Vec<_>>(),
            [(4, 2)]
        );
    }
}
