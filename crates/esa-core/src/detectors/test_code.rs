//! # Test code
//!
//! What the literal rules leave out of a file: a test file, and the test scopes inside a
//! production file. Every such rule has the option `include_test_files`, which keeps both.

use esa_grammars::Node;

use crate::analyze::Document;
use crate::test_file::is_test_file;

/// Whether a rule judges test code, as its `include_test_files` option says.
///
/// decision: test assertions routinely state expected values as literals, so a rule that reads
/// literals leaves test code out unless it is asked to keep it.
#[derive(Debug, Clone, Copy)]
pub struct TestCode {
    include: bool,
}

impl TestCode {
    pub fn new(include_test_files: bool) -> Self {
        Self {
            include: include_test_files,
        }
    }

    /// Whether the whole file is left out: a test file, when test code is not kept.
    pub fn exempts_file(&self, document: &Document) -> bool {
        !self.include && is_test_file(document.file_name)
    }

    /// Whether the subtree of a node is left out: a test scope, when test code is not kept.
    pub fn exempts_scope(&self, document: &Document, node: Node) -> bool {
        !self.include && (document.language.is_test_scope)(node, document.parsed)
    }
}
