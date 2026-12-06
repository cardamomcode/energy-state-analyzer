//! # esa-core
//!
//! The native analyzer's host-independent core: source text and options in, findings and reports
//! out. Nothing here reads a file, a process argument, or the clock, so the same code can sit
//! behind a command line, a language server, or a WebAssembly build.
//!
//! It is a port of `src/Core` and `src/Languages`, checked against the reference implementation by
//! the output parity harness (`parity/README.md`). The port is incremental: `languages::adapter_for`
//! and `detectors::DETECTORS` list what exists so far, and anything else is refused, never skipped.
//!
//! Reading path: `rule` and `violation` (what a finding is) → `options` (what a run is asked to do) →
//! `analyze` (the pipeline) → `detectors`, `syntax_errors`, `suppressions` (its stages) → `report`
//! (findings as the published JSON).

pub mod analyze;
pub mod body_lines;
pub mod detectors;
pub mod languages;
pub mod number;
pub mod options;
pub mod report;
pub mod rule;
pub mod suppressions;
pub mod syntax_errors;
pub mod test_file;
pub mod text;
pub mod traversal;
pub mod violation;

pub use esa_grammars::Grammar;
