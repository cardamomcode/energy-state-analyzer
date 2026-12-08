//! # Detector test support
//!
//! Runs one detector over source in one language and reduces its findings to what tests compare.

use esa_grammars::{Grammar, ParsedSource};

use crate::analyze::Document;
use crate::languages::adapter_for;
use crate::options::Options;
use crate::violation::{Rule, Severity, Violation};

/// One finding, with hotspots as `(line, weight)` pairs.
#[derive(Debug, PartialEq, Eq)]
pub struct Reported {
    pub rule: Rule,
    pub line: usize,
    pub column: usize,
    pub severity: Severity,
    pub message: String,
    pub hotspots: Vec<(usize, i64)>,
    /// What the rule measured, when it compares one number with its thresholds.
    pub measure: Option<i64>,
}

impl Reported {
    /// What the rule measured: the finding's `measure`, never a number read from its message.
    pub fn number(&self) -> i64 {
        self.measure.expect("the rule measures one number")
    }

    /// The first number in the message, for a rule that states a count and measures nothing
    /// against a threshold.
    pub fn stated_count(&self) -> i64 {
        let digits: String = self
            .message
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().expect("the message states a count")
    }
}

/// The findings of one detector for Python source in a file with a name no test-file rule matches.
pub fn python_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    python_findings_in("module.py", detector, source, options)
}

/// The findings of one detector for Python source in the file `file_name`.
pub fn python_findings_in(
    file_name: &str,
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::Python, file_name, detector, source, options)
}

/// The findings of one detector for TypeScript source in a file with a name no test-file rule
/// matches.
pub fn typescript_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::TypeScript, "module.ts", detector, source, options)
}

/// The findings of one detector for TypeScript source in a file of the given name.
pub fn typescript_findings_in(
    file_name: &str,
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::TypeScript, file_name, detector, source, options)
}

/// The findings of one detector for Kotlin source in a file with a name no test-file rule
/// matches.
pub fn kotlin_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::Kotlin, "Module.kt", detector, source, options)
}

/// The findings of one detector for C# source in a file with a name no test-file rule matches.
pub fn csharp_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::CSharp, "Module.cs", detector, source, options)
}

/// The findings of one detector for C++ source in a file with a name no test-file rule matches.
pub fn cpp_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::Cpp, "module.cpp", detector, source, options)
}

/// The findings of one detector for Erlang source in a file with a name no test-file rule
/// matches.
pub fn erlang_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::Erlang, "module.erl", detector, source, options)
}

/// The findings of one detector for Rust source in a file with a name no test-file rule matches.
pub fn rust_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::Rust, "module.rs", detector, source, options)
}

/// The findings of one detector for F# source in a file with a name no test-file rule matches.
pub fn fsharp_findings(
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    findings_in(Grammar::FSharp, "Module.fs", detector, source, options)
}

fn findings_in(
    grammar: Grammar,
    file_name: &str,
    detector: fn(&Document) -> Vec<Violation>,
    source: &str,
    options: &Options,
) -> Vec<Reported> {
    let parsed = ParsedSource::parse(grammar, source).unwrap();
    let language = adapter_for(grammar);
    detector(&Document {
        file_name,
        source,
        parsed: &parsed,
        language,
        options,
    })
    .into_iter()
    .map(|finding| Reported {
        rule: finding.rule,
        line: finding.line,
        column: finding.column,
        severity: finding.severity,
        measure: finding.measure,
        message: finding.message,
        hotspots: finding
            .hotspots
            .iter()
            .map(|hotspot| (hotspot.line, hotspot.weight))
            .collect(),
    })
    .collect()
}
