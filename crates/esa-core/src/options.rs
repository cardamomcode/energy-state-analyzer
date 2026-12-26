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

/// The three boundaries of a branch's size in steps. A finding needs the size to exceed `low`;
/// it is medium severity above `medium` and high severity above `high`.
///
/// decision: three boundaries where the other counted measures have two. A branch a little over
/// the limit is worth a hint and not worth failing a build, and `--fail-on` starts at medium.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockThresholds {
    pub low: i64,
    pub medium: i64,
    pub high: i64,
}

/// decision: 10, 15, and 25 steps. Measured on large code bases, the densest blocks of
/// well-kept code have 7 or 8 steps.
pub const DEFAULT_OVERSIZED_BLOCK: BlockThresholds = BlockThresholds {
    low: 10,
    medium: 15,
    high: 25,
};

/// Which rules a run reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSelection {
    /// The rules that are on by default, with those a host has switched on or off.
    Standard {
        /// The opt-in rules a host has switched on.
        enabled: BTreeSet<Rule>,
        /// The rules a host has switched off.
        disabled: BTreeSet<Rule>,
    },
    /// The named rules and no other, opt-in or not.
    Only(BTreeSet<Rule>),
}

impl Default for RuleSelection {
    /// Every rule that is on by default.
    fn default() -> Self {
        Self::Standard {
            enabled: BTreeSet::new(),
            disabled: BTreeSet::new(),
        }
    }
}

/// The rules a host can switch on or off.
///
/// decision: `suppression` and `syntax-error` are absent — both describe how far the report itself
/// can be trusted, so no selection may hide them. `naming` is absent because no detector emits it.
pub const SELECTABLE_RULES: [Rule; 14] = [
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
    Rule::OversizedBlock,
    Rule::ImpedanceMismatch,
];

/// The rules that run only when a host asks for them.
///
/// decision: a new rule whose findings have not been judged on enough code starts here. It
/// adds findings to code that was clean, so a project takes it up when it chooses to, and the
/// rule moves out of this list in a release that says so.
pub const OPT_IN_RULES: [Rule; 1] = [Rule::ImpedanceMismatch];

impl RuleSelection {
    /// The rules that are on by default, without the given ones.
    pub fn all_except(disabled: BTreeSet<Rule>) -> Self {
        Self::Standard {
            enabled: BTreeSet::new(),
            disabled,
        }
    }

    /// Whether a rule can produce findings under this selection. Rules that cannot be selected are
    /// always on.
    ///
    /// invariant: switching a rule off wins over switching it on.
    pub fn is_enabled(&self, rule: Rule) -> bool {
        match self {
            _ if !SELECTABLE_RULES.contains(&rule) => true,
            Self::Only(rules) => rules.contains(&rule),
            Self::Standard { enabled, disabled } => {
                !disabled.contains(&rule)
                    && (!OPT_IN_RULES.contains(&rule) || enabled.contains(&rule))
            }
        }
    }

    /// Whether a host has switched a rule off that would otherwise run. An opt-in rule that
    /// nobody switched on is not switched off.
    pub fn switches_off(&self, rule: Rule) -> bool {
        !self.is_enabled(rule) && !OPT_IN_RULES.contains(&rule)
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

/// Values so common as structure that a literal of them needs no name.
pub const STRUCTURAL_NUMBERS: [f64; 4] = [0.0, 1.0, -1.0, 2.0];

/// What the magic-number rule exempts and whether it looks at test files.
///
/// invariant: `allowlist` always holds `STRUCTURAL_NUMBERS`; a project adds to them and cannot
/// remove them.
#[derive(Debug, Clone, PartialEq)]
pub struct MagicNumberOptions {
    /// Values that are never reported, compared exactly.
    pub allowlist: Vec<f64>,
    pub include_test_files: bool,
    /// Whether numbers are reported at all. The `magic` rule covers numbers and strings; an
    /// editor switches the two separately.
    pub enabled: bool,
}

impl Default for MagicNumberOptions {
    fn default() -> Self {
        Self {
            allowlist: STRUCTURAL_NUMBERS.to_vec(),
            include_test_files: false,
            enabled: true,
        }
    }
}

impl MagicNumberOptions {
    /// These options with a project's values added to the allowlist, each value once.
    pub fn allowing(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        for value in values {
            if !self.allowlist.contains(&value) {
                self.allowlist.push(value);
            }
        }
        self
    }
}

/// String contents so common as structure that comparing against them needs no name.
pub const STRUCTURAL_STRINGS: [&str; 3] = ["", "utf-8", "__main__"];
/// A string is reported once it is compared or keyed against this many times in one file.
const DEFAULT_MIN_DUPLICATES: i64 = 2;

/// What the magic-string rule exempts, how often a string must recur, and whether it looks at
/// test files.
///
/// invariant: `allowlist` always holds `STRUCTURAL_STRINGS`; a project adds to them and cannot
/// remove them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagicStringOptions {
    pub min_duplicates: i64,
    /// String contents that are never reported, compared exactly.
    pub allowlist: Vec<String>,
    pub include_test_files: bool,
    /// Whether strings are reported at all; see `MagicNumberOptions::enabled`.
    pub enabled: bool,
}

impl Default for MagicStringOptions {
    fn default() -> Self {
        Self {
            min_duplicates: DEFAULT_MIN_DUPLICATES,
            allowlist: STRUCTURAL_STRINGS.map(str::to_owned).to_vec(),
            include_test_files: false,
            enabled: true,
        }
    }
}

impl MagicStringOptions {
    /// These options with a project's strings added to the allowlist, each string once.
    pub fn allowing(mut self, values: impl IntoIterator<Item = String>) -> Self {
        for value in values {
            if !self.allowlist.contains(&value) {
                self.allowlist.push(value);
            }
        }
        self
    }
}

/// A chain is worth a match statement from three branches on.
const DEFAULT_MATCH_MIN_BRANCHES: i64 = 3;

/// Whether the opaque-boolean rule looks at test files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpaqueBooleanOptions {
    pub include_test_files: bool,
}

/// The thresholds of the coherence checks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceOptions {
    /// A function is large above this many lines of code.
    pub large_function_lines: i64,
    /// A file may hold this many large functions.
    pub max_large_functions: i64,
    /// The share of names, of referencing functions, or of functions naming one domain type that
    /// makes a set one domain.
    pub single_domain_name_share: f64,
    /// The most distinct types per typed callable that is still cohesive.
    pub max_type_diversity_ratio: f64,
    /// The least share of callables with a usable annotation for a type verdict.
    pub min_typed_coverage: f64,
    /// F# only: this many opened siblings of one namespace are scope sprawl.
    pub sibling_open_threshold: i64,
    /// A file may import this many modules outside the standard library.
    pub import_breadth_threshold: i64,
    /// Above this many, import breadth is high severity.
    pub high_import_breadth_threshold: i64,
    /// Whether type-only imports count.
    pub count_type_only_imports: bool,
    /// This many names from one module are member fan-out.
    pub member_import_fan_out_threshold: i64,
    /// A file named as a helper file may hold this many free functions.
    pub utils_file_function_count: i64,
    /// Any other file may hold this many free functions.
    pub generic_function_count: i64,
    /// Above this many, function sprawl with positive evidence is high severity.
    pub high_function_count: i64,
    /// A class is measured for type diversity above this many methods.
    pub god_class_method_count_medium: i64,
    /// Above this many methods, a god class is high severity.
    pub god_class_method_count_high: i64,
    /// Too many large functions are high severity above the allowed number times this.
    pub large_function_severity_multiplier: f64,
}

/// The values the reference documents in `docs/configuration.md`.
const DEFAULT_COHERENCE: CoherenceOptions = CoherenceOptions {
    large_function_lines: 20,
    max_large_functions: 5,
    single_domain_name_share: 0.7,
    max_type_diversity_ratio: 0.4,
    min_typed_coverage: 0.5,
    sibling_open_threshold: 7,
    import_breadth_threshold: 10,
    high_import_breadth_threshold: 15,
    count_type_only_imports: true,
    member_import_fan_out_threshold: 10,
    utils_file_function_count: 8,
    generic_function_count: 12,
    high_function_count: 15,
    god_class_method_count_medium: 15,
    god_class_method_count_high: 25,
    large_function_severity_multiplier: 1.5,
};

impl Default for CoherenceOptions {
    fn default() -> Self {
        DEFAULT_COHERENCE
    }
}

/// When the calls of one function agree, for the impedance mismatch rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpedanceMismatchOptions {
    /// The fewest calls that must make the same adaptation.
    pub min_calls: i64,
    /// The least share of a function's calls in the file that must make it, from 0 to 1.
    pub min_share: f64,
}

/// The values the reference documents in `docs/configuration.md`.
const DEFAULT_IMPEDANCE_MISMATCH: ImpedanceMismatchOptions = ImpedanceMismatchOptions {
    min_calls: 3,
    min_share: 0.75,
};

/// Everything a run's detectors read besides the source.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub rules: RuleSelection,
    pub nesting: Thresholds,
    pub cyclomatic: Thresholds,
    pub cognitive: Thresholds,
    pub parameter_count: Thresholds,
    pub magic_number: MagicNumberOptions,
    pub magic_string: MagicStringOptions,
    pub opaque_boolean: OpaqueBooleanOptions,
    /// The fewest branches of an if/else-if chain that the match-opportunity rule reports.
    pub match_min_branches: i64,
    pub oversized_block: BlockThresholds,
    pub impedance_mismatch: ImpedanceMismatchOptions,
    pub coherence: CoherenceOptions,
}

impl Options {
    /// Sets whether the rules that skip test files look at them too.
    pub fn include_test_files(&mut self, included: bool) {
        self.magic_number.include_test_files = included;
        self.magic_string.include_test_files = included;
        self.opaque_boolean.include_test_files = included;
    }
}

impl Default for Options {
    /// The built-in defaults, the same values the reference documents in `docs/configuration.md`.
    fn default() -> Self {
        Self {
            rules: RuleSelection::default(),
            nesting: DEFAULT_NESTING,
            cyclomatic: DEFAULT_CYCLOMATIC,
            cognitive: DEFAULT_COGNITIVE,
            parameter_count: DEFAULT_PARAMETER_COUNT,
            magic_number: MagicNumberOptions::default(),
            magic_string: MagicStringOptions::default(),
            opaque_boolean: OpaqueBooleanOptions::default(),
            match_min_branches: DEFAULT_MATCH_MIN_BRANCHES,
            oversized_block: DEFAULT_OVERSIZED_BLOCK,
            impedance_mismatch: DEFAULT_IMPEDANCE_MISMATCH,
            coherence: CoherenceOptions::default(),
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

        let except = RuleSelection::all_except(BTreeSet::from([Rule::Nesting]));
        assert!(!except.is_enabled(Rule::Nesting));
        assert!(except.is_enabled(Rule::Magic));
        assert!(RuleSelection::default().is_enabled(Rule::Nesting));
    }

    #[test]
    fn an_opt_in_rule_runs_only_when_it_is_switched_on_or_named() {
        let rule = OPT_IN_RULES[0];
        assert!(!RuleSelection::default().is_enabled(rule));
        assert!(!RuleSelection::default().switches_off(rule));
        assert!(RuleSelection::Only(BTreeSet::from([rule])).is_enabled(rule));

        let on = RuleSelection::Standard {
            enabled: BTreeSet::from([rule]),
            disabled: BTreeSet::new(),
        };
        assert!(on.is_enabled(rule) && on.is_enabled(Rule::Nesting));

        let on_and_off = RuleSelection::Standard {
            enabled: BTreeSet::from([rule]),
            disabled: BTreeSet::from([rule, Rule::Nesting]),
        };
        assert!(!on_and_off.is_enabled(rule));
        assert!(on_and_off.switches_off(Rule::Nesting));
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
