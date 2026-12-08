//! # Violation
//!
//! Findings are the durable output of analysis: a source location, a rule, a severity, and
//! remediation text. They hold no syntax nodes, so they outlive the tree they were found in. This
//! module owns the severity names; `rule` owns the rule names.

pub use crate::rule::Rule;
use esa_grammars::Position;

/// How serious a finding is. The order is the order of seriousness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Low,
    Medium,
    High,
}

impl Severity {
    /// The severity of a finding that is at least medium: high when its measure is over the
    /// higher bar, and medium when it is only over the lower one.
    pub fn high_over<T: PartialOrd>(measure: T, higher_bar: T) -> Self {
        if measure > higher_bar {
            Self::High
        } else {
            Self::Medium
        }
    }

    /// The lowercase name used in JSON reports and by `--fail-on`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// The severity a report name denotes; `None` for any other text.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Low, Self::Medium, Self::High]
            .into_iter()
            .find(|severity| severity.name() == name)
    }
}

/// One source line's weight in a function's complexity, for painting a heatmap over its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotspot {
    pub line: usize,
    pub weight: i64,
}

/// A finding at a zero-based line and column, the column counted in UTF-16 code units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub line: usize,
    pub column: usize,
    pub rule: Rule,
    pub severity: Severity,
    pub message: String,
    pub hotspots: Vec<Hotspot>,
    /// What the rule measured, for a rule that compares one number with its thresholds: the
    /// nesting depth, the complexity, the parameter count. `None` for every other rule.
    ///
    /// decision: a report that needs the number reads it here and not out of `message`, so a
    /// reworded message cannot change a score. No report prints the field itself.
    pub measure: Option<i64>,
}

impl Violation {
    /// A finding at `at` with no hotspots and no measure.
    pub fn new(rule: Rule, severity: Severity, at: Position, message: String) -> Self {
        Self {
            line: at.line,
            column: at.column,
            rule,
            severity,
            message,
            hotspots: Vec::new(),
            measure: None,
        }
    }

    /// The same finding, stating what its rule measured.
    pub fn with_measure(self, measure: i64) -> Self {
        Self {
            measure: Some(measure),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severities_order_by_seriousness_and_read_back_from_their_names() {
        assert!(Severity::Low < Severity::Medium && Severity::Medium < Severity::High);
        assert_eq!(Severity::from_name("medium"), Some(Severity::Medium));
        assert_eq!(Severity::from_name("Medium"), None);
    }

    #[test]
    fn a_new_finding_has_no_hotspots_and_a_measure_only_when_given() {
        let at = Position { line: 3, column: 4 };
        let finding = Violation::new(Rule::Nesting, Severity::Low, at, "m".to_owned());
        assert_eq!((finding.line, finding.column), (3, 4));
        assert!(finding.hotspots.is_empty() && finding.measure.is_none());
        assert_eq!(finding.with_measure(6).measure, Some(6));
    }

    #[test]
    fn a_measure_over_the_higher_bar_is_high_and_otherwise_medium() {
        assert_eq!(Severity::high_over(6, 5), Severity::High);
        assert_eq!(Severity::high_over(5, 5), Severity::Medium);
        assert_eq!(Severity::high_over(2.5, 2.0), Severity::High);
    }
}
