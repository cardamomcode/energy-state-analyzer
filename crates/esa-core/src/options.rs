//! # Options
//!
//! What one analysis run is asked to do: which rules report, and how strict each is. Hosts build
//! these from a configuration file and command-line flags; the core only reads them.

use std::collections::BTreeSet;

use crate::violation::Rule;

/// The two boundaries of a counted measure. A finding needs the measure to exceed `medium`; it is
/// high severity when the measure also exceeds `high`.
///
/// decision: signed, because the reference accepts any integer from a flag or configuration file,
/// and a negative boundary is a valid way to report every occurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    pub medium: i64,
    pub high: i64,
}

/// Which rules a run reports.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RuleSelection {
    #[default]
    All,
    Only(BTreeSet<Rule>),
    AllExcept(BTreeSet<Rule>),
}

/// The rules a host can switch on or off.
///
/// decision: `suppression` and `syntax-error` are absent — both describe how far the report itself
/// can be trusted, so no selection may hide them. `naming` is absent because no detector emits it.
pub const SELECTABLE_RULES: [Rule; 15] = [
    Rule::Nesting,
    Rule::Complexity,
    Rule::Cognitive,
    Rule::Coherence,
    Rule::Magic,
    Rule::Parameters,
    Rule::Inversion,
    Rule::PrimitiveObsession,
    Rule::MatchOpportunity,
    Rule::LogicalControlFlow,
    Rule::OpaqueBoolean,
    Rule::ParseDontValidate,
    Rule::ErrorShadowing,
    Rule::RecoveryDominance,
    Rule::OversizedRecoveryBlock,
];

impl RuleSelection {
    /// Whether a rule can produce findings under this selection. Rules that cannot be selected are
    /// always on.
    pub fn is_enabled(&self, rule: Rule) -> bool {
        match self {
            Self::All => true,
            _ if !SELECTABLE_RULES.contains(&rule) => true,
            Self::Only(rules) => rules.contains(&rule),
            Self::AllExcept(rules) => !rules.contains(&rule),
        }
    }
}

/// Parse a comma-separated list of rule names, such as `magic,coherence`.
///
/// decision: every unknown name is reported, and an empty list is an error — a selection that
/// silently matched nothing would look like a clean run.
pub fn parse_rule_names(raw: &str) -> Result<BTreeSet<Rule>, String> {
    let names: Vec<&str> = raw
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let selectable = |name: &str| {
        SELECTABLE_RULES
            .into_iter()
            .find(|rule| rule.name() == name)
    };
    let unknown: Vec<&str> = names
        .iter()
        .copied()
        .filter(|name| selectable(name).is_none())
        .collect();
    let expected = SELECTABLE_RULES.map(Rule::name).join(", ");

    if names.is_empty() {
        Err(format!(
            "expected a comma-separated list of rules ({expected})"
        ))
    } else if unknown.is_empty() {
        Ok(names.into_iter().filter_map(selectable).collect())
    } else {
        Err(format!(
            "unknown rule {} (expected one of: {expected})",
            unknown.join(", ")
        ))
    }
}

/// Nesting is reported above 3 enclosing control nodes and is high severity above 5.
const DEFAULT_NESTING: Thresholds = Thresholds { medium: 3, high: 5 };
/// A callable is reported above 10 independent paths and is high severity above 15.
const DEFAULT_CYCLOMATIC: Thresholds = Thresholds {
    medium: 10,
    high: 15,
};
/// A callable is reported above 5 explicit parameters and is high severity above 8.
const DEFAULT_PARAMETER_COUNT: Thresholds = Thresholds { medium: 5, high: 8 };
/// A callable is reported above a cognitive score of 15 and is high severity above 25.
const DEFAULT_COGNITIVE: Thresholds = Thresholds {
    medium: 15,
    high: 25,
};

/// Everything a run's detectors read besides the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub rules: RuleSelection,
    pub nesting: Thresholds,
    pub cyclomatic: Thresholds,
    pub cognitive: Thresholds,
    pub parameter_count: Thresholds,
}

impl Default for Options {
    /// The built-in defaults, the same values the reference documents in `docs/configuration.md`.
    fn default() -> Self {
        Self {
            rules: RuleSelection::All,
            nesting: DEFAULT_NESTING,
            cyclomatic: DEFAULT_CYCLOMATIC,
            cognitive: DEFAULT_COGNITIVE,
            parameter_count: DEFAULT_PARAMETER_COUNT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_switches_only_selectable_rules() {
        let only = RuleSelection::Only(BTreeSet::from([Rule::Nesting]));
        assert!(only.is_enabled(Rule::Nesting));
        assert!(!only.is_enabled(Rule::Magic));
        assert!(only.is_enabled(Rule::SyntaxError) && only.is_enabled(Rule::Suppression));

        let except = RuleSelection::AllExcept(BTreeSet::from([Rule::Nesting]));
        assert!(!except.is_enabled(Rule::Nesting));
        assert!(except.is_enabled(Rule::Magic));
        assert!(RuleSelection::All.is_enabled(Rule::Nesting));
    }

    #[test]
    fn rule_names_parse_with_spaces_and_empty_entries_ignored() {
        let rules = parse_rule_names(" magic, nesting ,,").unwrap();
        assert_eq!(rules, BTreeSet::from([Rule::Magic, Rule::Nesting]));
    }

    #[test]
    fn unknown_unselectable_and_empty_lists_are_errors() {
        assert!(
            parse_rule_names("nseting,wat")
                .unwrap_err()
                .starts_with("unknown rule nseting, wat (expected one of: nesting, complexity")
        );
        assert!(parse_rule_names("syntax-error").is_err());
        assert!(
            parse_rule_names(" , ")
                .unwrap_err()
                .starts_with("expected a comma-separated list of rules (nesting")
        );
    }
}
