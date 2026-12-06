//! # Rule
//!
//! The categories of finding and their public names, shared by detection, suppression, rule
//! selection, and reporting.

/// The category of a finding, shared by detection, suppression, and reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    Nesting,
    Complexity,
    Cognitive,
    Naming,
    Coherence,
    Magic,
    Parameters,
    Inversion,
    PrimitiveObsession,
    MatchOpportunity,
    LogicalControlFlow,
    OpaqueBoolean,
    ErrorShadowing,
    RecoveryDominance,
    OversizedRecoveryBlock,
    Suppression,
    ParseDontValidate,
    SyntaxError,
}

impl Rule {
    /// Every rule.
    pub const ALL: [Rule; 18] = [
        Rule::Nesting,
        Rule::Complexity,
        Rule::Cognitive,
        Rule::Naming,
        Rule::Coherence,
        Rule::Magic,
        Rule::Parameters,
        Rule::Inversion,
        Rule::PrimitiveObsession,
        Rule::MatchOpportunity,
        Rule::LogicalControlFlow,
        Rule::OpaqueBoolean,
        Rule::ErrorShadowing,
        Rule::RecoveryDominance,
        Rule::OversizedRecoveryBlock,
        Rule::Suppression,
        Rule::ParseDontValidate,
        Rule::SyntaxError,
    ];

    /// The rule's public name: the `type` of a JSON finding and the word written after
    /// `esa-ignore:`.
    ///
    /// invariant: these strings are a published contract; a rename breaks stored reports and every
    /// suppression comment in users' code.
    // An exhaustive name table, one arm per rule, whose completeness the compiler checks.
    // esa-ignore: complexity
    pub fn name(self) -> &'static str {
        match self {
            Self::Nesting => "nesting",
            Self::Complexity => "complexity",
            Self::Cognitive => "cognitive",
            Self::Naming => "naming",
            Self::Coherence => "coherence",
            Self::Magic => "magic",
            Self::Parameters => "parameters",
            Self::Inversion => "inversion",
            Self::PrimitiveObsession => "primitive-obsession",
            Self::MatchOpportunity => "match-opportunity",
            Self::LogicalControlFlow => "logical-control-flow",
            Self::OpaqueBoolean => "opaque-boolean",
            Self::ErrorShadowing => "error-shadowing",
            Self::RecoveryDominance => "recovery-dominance",
            Self::OversizedRecoveryBlock => "oversized-recovery-block",
            Self::Suppression => "suppression",
            Self::ParseDontValidate => "parse-dont-validate",
            Self::SyntaxError => "syntax-error",
        }
    }

    /// The rule a public name denotes; `None` for any other text.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_name_reads_back_as_its_rule() {
        for rule in Rule::ALL {
            assert_eq!(Rule::from_name(rule.name()), Some(rule));
        }
        assert_eq!(Rule::from_name("nseting"), None);
    }
}
