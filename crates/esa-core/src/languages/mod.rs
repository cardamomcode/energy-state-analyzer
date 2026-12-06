//! # Languages
//!
//! Per-grammar knowledge for the detectors. An adapter translates one grammar's node kinds into
//! the facts the shared detectors ask for; it never infers meaning the syntax does not show.

mod python;

use esa_grammars::Grammar;

/// What the detectors need to know about one grammar.
///
/// decision: a struct of data and plain functions, one static value per grammar — detectors stay
/// free of grammar names, and a grammar that lacks a construct lists nothing for it.
pub struct LanguageAdapter {
    /// Node kinds that open one more level of control-flow nesting.
    pub nesting_control_kinds: &'static [&'static str],
}

/// The adapter for a grammar, or `None` while the grammar has not been ported.
///
/// invariant: a host must treat `None` as a failure of the run. A file that was not analyzed is
/// never reported as a file without findings.
pub fn adapter_for(grammar: Grammar) -> Option<&'static LanguageAdapter> {
    match grammar {
        Grammar::Python => Some(&python::ADAPTER),
        Grammar::FSharp
        | Grammar::TypeScript
        | Grammar::Tsx
        | Grammar::Kotlin
        | Grammar::Cpp
        | Grammar::CSharp
        | Grammar::Erlang
        | Grammar::Rust => None,
    }
}
