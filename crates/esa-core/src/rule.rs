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
    OversizedBlock,
    Suppression,
    ParseDontValidate,
    SyntaxError,
    ImpedanceMismatch,
}

impl Rule {
    /// Every rule.
    pub const ALL: [Rule; 17] = [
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
        Rule::OversizedBlock,
        Rule::Suppression,
        Rule::ParseDontValidate,
        Rule::SyntaxError,
        Rule::ImpedanceMismatch,
    ];

    /// The rule's public name: the `type` of a JSON finding and the word written after
    /// `esa-ignore:`.
    ///
    /// invariant: these strings are a published contract; a rename breaks stored reports and every
    /// suppression comment in users' code.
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
            Self::OversizedBlock => "oversized-block",
            Self::Suppression => "suppression",
            Self::ParseDontValidate => "parse-dont-validate",
            Self::SyntaxError => "syntax-error",
            Self::ImpedanceMismatch => "impedance-mismatch",
        }
    }

    /// The rule a public name denotes; `None` for any other text.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.name() == name)
    }

    /// The rule a name in a suppression comment denotes: a public name, or the name of a
    /// retired rule, which denotes the rule that replaced it.
    ///
    /// decision: the three error-boundary rules were replaced by `oversized-block`, and their
    /// names still suppress it. A comment written for the old rule marks the same code as a
    /// deliberate exception, and it must not turn into a note about an unknown name.
    /// invariant: a retired name is accepted in suppression comments only. Rule selection and
    /// reports use the current names.
    pub fn from_suppression_name(name: &str) -> Option<Self> {
        let replacement = RETIRED_NAMES
            .iter()
            .find(|(retired, _)| *retired == name)
            .map(|(_, replacement)| *replacement);
        Self::from_name(name).or(replacement)
    }
}

/// The names of retired rules, each with the rule that replaced it.
///
/// invariant: the identifiers of these rules, ESA013, ESA016, and ESA017, are not given to
/// another rule.
const RETIRED_NAMES: [(&str, Rule); 3] = [
    ("error-shadowing", Rule::OversizedBlock),
    ("recovery-dominance", Rule::OversizedBlock),
    ("oversized-recovery-block", Rule::OversizedBlock),
];

/// What reports publish about a rule besides its name.
struct Published {
    rule: Rule,
    /// The opaque identifier tools group findings by.
    id: &'static str,
    /// The rule's name as one capitalized word.
    type_name: &'static str,
    /// The file name, without suffix, of the rule's documentation page.
    page: &'static str,
}

const DOCUMENTATION_ROOT: &str =
    "https://github.com/cardamomcode/energy-state-analyzer/tree/main/docs/detectors";

/// decision: identifiers are sequential in the order rules were published, not derived from
/// names, so renaming a rule never breaks a stored SARIF baseline, an editor link, or a
/// documentation reference.
/// invariant: every rule has exactly one row; a test checks it.
const PUBLISHED: [Published; 17] = [
    Published {
        rule: Rule::Nesting,
        id: "ESA001",
        type_name: "Nesting",
        page: "excessive-nesting",
    },
    Published {
        rule: Rule::Complexity,
        id: "ESA002",
        type_name: "Complexity",
        page: "cyclomatic-complexity",
    },
    Published {
        rule: Rule::Cognitive,
        id: "ESA003",
        type_name: "Cognitive",
        page: "cognitive-complexity",
    },
    Published {
        rule: Rule::Naming,
        id: "ESA004",
        type_name: "Naming",
        page: "file-coherence",
    },
    Published {
        rule: Rule::Coherence,
        id: "ESA005",
        type_name: "Coherence",
        page: "file-coherence",
    },
    Published {
        rule: Rule::Magic,
        id: "ESA006",
        type_name: "Magic",
        page: "magic-values",
    },
    Published {
        rule: Rule::Parameters,
        id: "ESA007",
        type_name: "Parameters",
        page: "parameter-explosion",
    },
    Published {
        rule: Rule::Inversion,
        id: "ESA008",
        type_name: "Inversion",
        page: "inversion-opportunities",
    },
    Published {
        rule: Rule::PrimitiveObsession,
        id: "ESA009",
        type_name: "PrimitiveObsession",
        page: "primitive-obsession",
    },
    Published {
        rule: Rule::MatchOpportunity,
        id: "ESA010",
        type_name: "MatchOpportunity",
        page: "match-opportunities",
    },
    Published {
        rule: Rule::LogicalControlFlow,
        id: "ESA011",
        type_name: "LogicalControlFlow",
        page: "logical-operator-control-flow",
    },
    Published {
        rule: Rule::OpaqueBoolean,
        id: "ESA012",
        type_name: "OpaqueBoolean",
        page: "opaque-boolean-literal",
    },
    Published {
        rule: Rule::OversizedBlock,
        id: "ESA019",
        type_name: "OversizedBlock",
        page: "oversized-block",
    },
    Published {
        rule: Rule::Suppression,
        id: "ESA014",
        type_name: "Suppression",
        page: "suppression",
    },
    Published {
        rule: Rule::ParseDontValidate,
        id: "ESA015",
        type_name: "ParseDontValidate",
        page: "parse-dont-validate",
    },
    Published {
        rule: Rule::SyntaxError,
        id: "ESA018",
        type_name: "SyntaxError",
        page: "syntax-errors",
    },
    Published {
        rule: Rule::ImpedanceMismatch,
        id: "ESA020",
        type_name: "ImpedanceMismatch",
        page: "impedance-mismatch",
    },
];

impl Rule {
    fn published(self) -> &'static Published {
        PUBLISHED
            .iter()
            .find(|entry| entry.rule == self)
            .expect("every rule has a row in the table")
    }

    /// The rule's stable identifier, such as `ESA006`.
    pub fn id(self) -> &'static str {
        self.published().id
    }

    /// The rule's name as one capitalized word, such as `PrimitiveObsession`.
    pub fn type_name(self) -> &'static str {
        self.published().type_name
    }

    /// The rule's name as shown to a reader. Oversized block has a title that differs from its
    /// public name.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::OversizedBlock => "Oversized Block",
            other => other.name(),
        }
    }

    /// The address of the rule's documentation page.
    pub fn help_uri(self) -> String {
        format!("{DOCUMENTATION_ROOT}/{}.md", self.published().page)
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

    #[test]
    fn the_name_of_a_retired_rule_suppresses_the_rule_that_replaced_it() {
        for retired in [
            "error-shadowing",
            "recovery-dominance",
            "oversized-recovery-block",
        ] {
            assert_eq!(Rule::from_name(retired), None);
            assert_eq!(
                Rule::from_suppression_name(retired),
                Some(Rule::OversizedBlock)
            );
        }
        assert_eq!(Rule::from_suppression_name("nesting"), Some(Rule::Nesting));
        assert_eq!(Rule::from_suppression_name("nseting"), None);
    }

    #[test]
    fn every_rule_is_published_once_under_its_own_identifier() {
        let mut ids: Vec<&str> = Rule::ALL.into_iter().map(Rule::id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Rule::ALL.len());
        assert_eq!(PUBLISHED.len(), Rule::ALL.len());
        assert_eq!(
            (Rule::Magic.id(), Rule::Magic.type_name()),
            ("ESA006", "Magic")
        );
        assert_eq!(
            Rule::SyntaxError.help_uri(),
            "https://github.com/cardamomcode/energy-state-analyzer/tree/main/docs/detectors/syntax-errors.md"
        );
        assert_eq!(Rule::OversizedBlock.display_name(), "Oversized Block");
        assert_eq!(Rule::Magic.display_name(), "magic");
    }
}
