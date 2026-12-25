//! # esa-core
//!
//! The native analyzer's host-independent core: source text and options in, findings and reports
//! out. Nothing here reads a file, a process argument, or the clock, so the same code can sit
//! behind a command line, a language server, or a WebAssembly build.
//!
//! Its output is pinned by the output parity harness (`parity/README.md`): every rule
//! (`detectors::DETECTORS`) in every language (`languages::adapter_for`). It began as a port of an
//! F# analyzer, which comments here call "the reference"; that analyzer is gone, and such a comment
//! now records behavior the golden files pin.
//!
//! Reading path: `rule` and `violation` (what a finding is) → `options` (what a run is asked to do) →
//! `analyze` (the pipeline) → `detectors`, `syntax_errors`, `suppressions` (its stages) → `report`
//! (findings as the published JSON).

pub mod analyze;
pub mod config;
pub(crate) mod detectors;
pub mod duplicates;
pub(crate) mod grouping;
pub mod ignore;
pub(crate) mod languages;
pub(crate) mod number;
pub mod options;
pub mod report;
pub mod rule;
pub(crate) mod suppressions;
pub(crate) mod syntax_errors;
pub(crate) mod test_file;
pub mod text;
pub(crate) mod traversal;
pub mod violation;

pub use esa_grammars::Grammar;
