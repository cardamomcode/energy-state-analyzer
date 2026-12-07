//! Builders for report tests.

use super::FileResult;
use crate::violation::{Rule, Severity, Violation};

/// A finding at line 2, column 4, without hotspots.
pub fn finding(rule: Rule, severity: Severity, message: &str) -> Violation {
    Violation {
        line: 2,
        column: 4,
        rule,
        severity,
        message: message.to_owned(),
        hotspots: Vec::new(),
        measure: None,
    }
}

pub fn file(file_path: &str, violations: Vec<Violation>) -> FileResult {
    FileResult {
        file_path: file_path.to_owned(),
        violations,
    }
}
