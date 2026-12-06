//! # Analyze
//!
//! The pipeline for one document: parse, run the enabled detectors, lead with any syntax-error
//! finding, and apply suppressions once to the complete result. This is the single place where
//! detectors are composed, for every host.

use std::fmt;

use esa_grammars::{Grammar, ParseError, ParsedSource};

use crate::detectors::cognitive::cognitive;
use crate::detectors::cyclomatic::cyclomatic;
use crate::detectors::nesting::nesting;
use crate::detectors::parameter_count::parameter_count;
use crate::languages::{LanguageAdapter, adapter_for};
use crate::options::Options;
use crate::suppressions::apply_suppressions;
use crate::syntax_errors::syntax_error_findings;
use crate::violation::{Rule, Violation};

/// Everything a detector reads: the source, its tree, the grammar's adapter, and the options.
pub struct Document<'a> {
    pub source: &'a str,
    pub parsed: &'a ParsedSource,
    pub language: &'a LanguageAdapter,
    pub options: &'a Options,
}

/// One detector: the rule that switches it and the function that runs it.
pub struct Detector {
    pub rule: Rule,
    pub run: fn(&Document) -> Vec<Violation>,
}

/// The detectors in the order their findings appear in a result.
///
/// invariant: this order is part of the report contract. The reference runs primitive obsession,
/// parse-don't-validate, opaque boolean, logical control flow, match opportunity, inversion, error
/// shadowing, parameter count, magic string, magic number, coherence, cognitive, cyclomatic, and
/// nesting, in that order; a ported detector takes its place in that sequence.
pub const DETECTORS: [Detector; 4] = [
    Detector {
        rule: Rule::Parameters,
        run: parameter_count,
    },
    Detector {
        rule: Rule::Cognitive,
        run: cognitive,
    },
    Detector {
        rule: Rule::Complexity,
        run: cyclomatic,
    },
    Detector {
        rule: Rule::Nesting,
        run: nesting,
    },
];

/// Why a document could not be analyzed. A failed analysis yields no findings at all.
#[derive(Debug)]
pub enum AnalysisError {
    /// The grammar parses, but its detectors' adapter has not been ported yet.
    LanguageNotPorted(Grammar),
    Parse(ParseError),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LanguageNotPorted(grammar) => {
                write!(
                    f,
                    "{} is not supported by the native analyzer yet",
                    grammar.language_id()
                )
            }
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
    source: &str,
    grammar: Grammar,
    options: &Options,
) -> Result<Vec<Violation>, AnalysisError> {
    let language = adapter_for(grammar).ok_or(AnalysisError::LanguageNotPorted(grammar))?;
    let parsed = ParsedSource::parse(grammar, source).map_err(AnalysisError::Parse)?;
    let document = Document {
        source,
        parsed: &parsed,
        language,
        options,
    };

    let detected = DETECTORS
        .iter()
        .filter(|detector| options.rules.is_enabled(detector.rule))
        .flat_map(|detector| (detector.run)(&document));
    let findings: Vec<Violation> = syntax_error_findings(&parsed)
        .into_iter()
        .chain(detected)
        .collect();
    Ok(apply_suppressions(findings, source, &options.rules))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::options::RuleSelection;

    const DEEP: &str = "if a:\n if b:\n  if c:\n   if d:\n    if e:\n     pass\n";

    fn rules_of(findings: &[Violation]) -> Vec<Rule> {
        findings.iter().map(|finding| finding.rule).collect()
    }

    #[test]
    fn a_document_yields_its_detector_findings() {
        let findings = analyze(DEEP, Grammar::Python, &Options::default()).unwrap();
        assert_eq!(rules_of(&findings), [Rule::Nesting]);
    }

    #[test]
    fn a_switched_off_detector_reports_nothing() {
        let options = Options {
            rules: RuleSelection::AllExcept(BTreeSet::from([Rule::Nesting])),
            ..Options::default()
        };
        assert_eq!(analyze(DEEP, Grammar::Python, &options).unwrap(), []);
    }

    #[test]
    fn the_syntax_finding_leads_and_directive_findings_trail() {
        let source = format!("{DEEP}def f(:\n    pass\nx = 1  # esa-ignore: nesting\n");
        let findings = analyze(&source, Grammar::Python, &Options::default()).unwrap();

        assert_eq!(
            rules_of(&findings),
            [Rule::SyntaxError, Rule::Nesting, Rule::Suppression]
        );
    }

    #[test]
    fn a_suppressed_finding_is_removed() {
        let source = DEEP.replace("    if e:", "    if e:  # esa-ignore: nesting");
        assert_eq!(
            analyze(&source, Grammar::Python, &Options::default()).unwrap(),
            []
        );
    }

    #[test]
    fn a_language_without_an_adapter_is_an_error_not_a_clean_result() {
        let error = analyze("fn main() {}", Grammar::Rust, &Options::default()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "rust is not supported by the native analyzer yet"
        );
    }
}
