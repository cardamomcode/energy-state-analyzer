//! # esa-grammars
//!
//! The tree-sitter grammars of Energy State Analyzer: which grammar a file name selects, and a
//! parse of a text into a tree with positions the detectors can report.
//!
//! Reading path: `grammar` (file name to grammar) → `source` (text to tree, and positions back
//! out) → `macro_bodies` (how the code inside Rust macros gets into that tree).

mod grammar;
mod kinds;
mod macro_bodies;
mod source;

pub use grammar::Grammar;
pub use kinds::NodeKind;
pub use source::{ParseError, ParsedSource, Position};
/// The runtime's tree types, re-exported so dependants use the pinned runtime version.
pub use tree_sitter::{Node, Tree, TreeCursor};
