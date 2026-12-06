//! # esa-grammars
//!
//! The tree-sitter grammars of Energy State Analyzer as native code: which grammar a file name
//! selects, and a parse whose tree and positions equal what `web-tree-sitter` produces from the
//! bundled `grammars/*.wasm` files for the same text.
//!
//! That equality is the crate's contract. The detectors of a native implementation read these
//! trees, and its findings can only match the reference implementation's if the trees do.
//! `tree-parity.sh` checks it over every fixture and over deliberately broken variants of them.
//!
//! Reading path: `grammar` (file name to grammar) → `source` (text to tree, and positions back
//! out) → `outline` (the text form of a tree that the parity check compares).

mod grammar;
mod outline;
mod source;

pub use grammar::Grammar;
pub use outline::outline;
pub use source::{ParseError, ParsedSource, Position};
/// The runtime's tree types, re-exported so dependants use the pinned runtime version.
pub use tree_sitter::{Node, Tree, TreeCursor};
