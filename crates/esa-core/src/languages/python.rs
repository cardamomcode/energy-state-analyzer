//! # Python
//!
//! Adapter for the `tree-sitter-python` grammar.

use super::LanguageAdapter;

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    nesting_control_kinds: &[
        "if_statement",
        "for_statement",
        "while_statement",
        "with_statement",
        "try_statement",
        "match_statement",
    ],
};
