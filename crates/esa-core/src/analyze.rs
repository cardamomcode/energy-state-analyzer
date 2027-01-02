//! # Analyze
//!
//! The pipeline for one document: parse, run the enabled detectors, lead with any syntax-error
//! finding, and apply suppressions once to the complete result. This is the single place where
//! detectors are composed, for every host.

use std::fmt;

use esa_grammars::{Grammar, ParseError, ParsedSource};

use crate::detectors::DETECTORS;
use crate::languages::{LanguageAdapter, adapter_for};
use crate::options::Options;
use crate::suppressions::apply_suppressions;
use crate::syntax_errors::syntax_error_findings;
use crate::violation::Violation;

/// Everything a detector reads: the source, its tree, the grammar's adapter, and the options.
pub struct Document<'a> {
    /// The file's path as the host knows it; only the test-file rules read it.
    pub file_name: &'a str,
    pub source: &'a str,
    pub parsed: &'a ParsedSource,
    pub language: &'a LanguageAdapter,
    pub options: &'a Options,
}

/// A file to analyze: the path the rules know it by, and its text.
#[derive(Debug, Clone, Copy)]
pub struct SourceFile<'a> {
    /// The file's path as the host knows it; only the test-file rules read it.
    pub name: &'a str,
    pub text: &'a str,
}

/// Why a document could not be analyzed. A failed analysis yields no findings at all.
#[derive(Debug)]
pub enum AnalysisError {
    Parse(ParseError),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for AnalysisError {}

/// Analyze one document and return its findings.
///
/// invariant: the result is the syntax-error finding (if any), then each enabled detector's
/// findings in `DETECTORS` order, with suppressed findings removed, then the findings about the
/// suppression directives themselves.
/// decision: the syntax-error finding is not a switchable detector — it qualifies every other
/// finding in the file, so it is always produced and only an `esa-ignore` can silence it.
pub fn analyze(
    file: SourceFile,
    grammar: Grammar,
    options: &Options,
) -> Result<Vec<Violation>, AnalysisError> {
    let (file_name, source) = (file.name, file.text);
    let language = adapter_for(grammar);
    let parsed =
        ParsedSource::parse_with_macro_bodies(grammar, source).map_err(AnalysisError::Parse)?;
    let document = Document {
        file_name,
        source,
        parsed: &parsed,
        language,
        options,
    };

    let detected = DETECTORS
        .iter()
        .filter(|detector| {
            detector
                .rules
                .iter()
                .any(|rule| options.rules.is_enabled(*rule))
        })
        .flat_map(|detector| (detector.run)(&document));
    let findings: Vec<Violation> = syntax_error_findings(&parsed)
        .into_iter()
        .chain(detected)
        .collect();
    Ok(apply_suppressions(findings, source, &options.rules))
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::options::{RuleSelection, SELECTABLE_RULES};
    use crate::violation::Rule;

    const DEEP: &str = "if a:\n if b:\n  if c:\n   if d:\n    if e:\n     pass\n";

    fn module(text: &str) -> SourceFile<'_> {
        SourceFile {
            name: "module.py",
            text,
        }
    }

    fn rules_of(findings: &[Violation]) -> Vec<Rule> {
        findings.iter().map(|finding| finding.rule).collect()
    }

    #[test]
    fn a_document_yields_its_detector_findings() {
        let findings = analyze(module(DEEP), Grammar::Python, &Options::default()).unwrap();
        assert_eq!(rules_of(&findings), [Rule::Nesting]);
    }

    #[test]
    fn jsx_is_read_by_the_tsx_grammar_and_angle_assertions_by_the_typescript_one() {
        let component = "export function Page(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean) {\n  if (a) { if (b) { if (c) { if (d) { if (e) { return <p>deep</p>; } } } } }\n  return <p>shallow</p>;\n}\n";
        let tsx = analyze(
            SourceFile {
                name: "Page.tsx",
                text: component,
            },
            Grammar::Tsx,
            &Options::default(),
        )
        .unwrap();
        assert!(rules_of(&tsx).contains(&Rule::Nesting));
        assert!(!rules_of(&tsx).contains(&Rule::SyntaxError));

        let asserted = "const n = <number>value;\n";
        let ts = analyze(
            SourceFile {
                name: "assert.ts",
                text: asserted,
            },
            Grammar::TypeScript,
            &Options::default(),
        )
        .unwrap();
        assert_eq!(ts, []);
    }

    fn rust_findings(source: &str) -> Vec<Violation> {
        let file = SourceFile {
            name: "lib.rs",
            text: source,
        };
        analyze(file, Grammar::Rust, &Options::default()).unwrap()
    }

    #[test]
    fn code_in_a_rust_macro_is_judged_like_the_same_code_outside_it() {
        let findings = rust_findings;
        let plain = "fn f(a: A) {\n           {\n if a.b { if a.c { if a.d { if a.e { if a.f { g(); } } } } } } }\n";
        let in_macro = plain.replace("          {", "  result! {");

        assert!(rules_of(&findings(plain)).contains(&Rule::Nesting));
        assert_eq!(findings(&in_macro), findings(plain));
    }

    /// Nested conditions are found in a macro body whatever else the file or the body holds.
    #[test]
    fn a_rust_macro_body_is_read_beside_other_macros_comments_and_keyword_forms() {
        const NESTED: &str = "if a { if b { if c { if d { if e { g(); } } } } }";
        for source in [
            format!("struct S(T![a], T![self]); fn f() {{ result! {{ {NESTED} }} }}"),
            format!("fn f() {{ result! {{ // what\n -> Result<_, E>;\n let! a = b; {NESTED} }} }}"),
            format!("fn f() {{ result! {{ let!\tx = a; {NESTED} }} }}"),
            format!("fn f() {{ result! {{ try!{{ a }} with e => {{ b }}; {NESTED} }} }}"),
        ] {
            let rules = rules_of(&rust_findings(&source));
            assert!(rules.contains(&Rule::Nesting), "{source}: {rules:?}");
        }
        let spelled_out = format!("fn f() {{ let s = stringify!({{ {NESTED} }}); }}");
        assert_eq!(rust_findings(&spelled_out), []);
    }

    #[test]
    fn a_rust_macro_nested_past_any_real_code_is_analyzed_without_ending_the_process() {
        let depth = 30_000;
        let source = format!("fn f() {{ m! {}{} }}", "{".repeat(depth), "}".repeat(depth));
        assert_eq!(rust_findings(&source), []);
    }

    #[test]
    fn every_item_of_a_rust_macro_under_cfg_test_is_test_code() {
        let items = "quickcheck! { fn a(x: u8) -> bool { check(x, true) } fn b(x: u8) -> bool { check(x, true) } }";
        assert_eq!(rust_findings(&format!("#[cfg(test)]\n{items}")), []);
        assert_eq!(
            rules_of(&rust_findings(items)),
            [Rule::OpaqueBoolean, Rule::OpaqueBoolean]
        );
    }

    #[test]
    fn a_macro_body_that_is_not_rust_is_no_syntax_error() {
        let file = SourceFile {
            name: "lib.rs",
            text: "fn f() -> Value { json!({ \"a\": [1, 0] }) }\n",
        };
        assert_eq!(
            analyze(file, Grammar::Rust, &Options::default()).unwrap(),
            []
        );
    }

    #[test]
    fn a_switched_off_detector_reports_nothing() {
        let options = Options {
            rules: RuleSelection::all_except(BTreeSet::from([Rule::Nesting])),
            ..Options::default()
        };
        assert_eq!(
            analyze(module(DEEP), Grammar::Python, &options).unwrap(),
            []
        );
    }

    #[test]
    fn the_syntax_finding_leads_and_directive_findings_trail() {
        let source = format!("{DEEP}def f(:\n    pass\nx = 1  # esa-ignore: nesting\n");
        let findings = analyze(module(&source), Grammar::Python, &Options::default()).unwrap();

        assert_eq!(
            rules_of(&findings),
            [Rule::SyntaxError, Rule::Nesting, Rule::Suppression]
        );
    }

    #[test]
    fn a_suppressed_finding_is_removed() {
        let source = DEEP.replace("    if e:", "    if e:  # esa-ignore: nesting");
        assert_eq!(
            analyze(module(&source), Grammar::Python, &Options::default()).unwrap(),
            []
        );
    }

    #[test]
    /// invariant: a rule that can be selected is a rule that is checked, so a host never has to
    /// ask whether a selection can be served.
    fn every_selectable_rule_has_a_detector() {
        let without: Vec<Rule> = SELECTABLE_RULES
            .into_iter()
            .filter(|rule| {
                !DETECTORS
                    .iter()
                    .any(|detector| detector.rules.contains(rule))
            })
            .collect();
        assert_eq!(without, []);
    }
}
