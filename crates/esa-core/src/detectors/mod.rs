//! # Detectors
//!
//! Each detector is a pure function from one parsed document to the findings of one rule family.

pub mod callables;
pub mod cognitive;
pub mod cyclomatic;
pub mod inversion;
pub mod logical_control_flow;
pub mod magic_number;
pub mod magic_string;
pub mod match_opportunity;
pub mod nesting;
pub mod opaque_boolean;
pub mod parameter_count;
pub mod parse_dont_validate;
#[cfg(test)]
pub mod test_support;

use crate::analyze::Document;
use crate::violation::{Rule, Violation};

/// One detector: the rule that switches it and the function that runs it.
pub struct Detector {
    pub rule: Rule,
    pub run: fn(&Document) -> Vec<Violation>,
}

/// The detectors in the order their findings appear in a result.
///
/// invariant: this order is part of the report contract. The reference runs primitive obsession,
/// parse-don't-validate, opaque boolean, logical control flow, match opportunity, inversion, error
/// shadowing, parameter count, magic string, magic number, coherence, cognitive, cyclomatic, and
/// nesting, in that order; a ported detector takes its place in that sequence.
pub const DETECTORS: [Detector; 11] = [
    Detector {
        rule: Rule::ParseDontValidate,
        run: parse_dont_validate::parse_dont_validate,
    },
    Detector {
        rule: Rule::OpaqueBoolean,
        run: opaque_boolean::opaque_boolean,
    },
    Detector {
        rule: Rule::LogicalControlFlow,
        run: logical_control_flow::logical_control_flow,
    },
    Detector {
        rule: Rule::MatchOpportunity,
        run: match_opportunity::match_opportunity,
    },
    Detector {
        rule: Rule::Inversion,
        run: inversion::inversion,
    },
    Detector {
        rule: Rule::Parameters,
        run: parameter_count::parameter_count,
    },
    Detector {
        rule: Rule::Magic,
        run: magic_string::magic_string,
    },
    Detector {
        rule: Rule::Magic,
        run: magic_number::magic_number,
    },
    Detector {
        rule: Rule::Cognitive,
        run: cognitive::cognitive,
    },
    Detector {
        rule: Rule::Complexity,
        run: cyclomatic::cyclomatic,
    },
    Detector {
        rule: Rule::Nesting,
        run: nesting::nesting,
    },
];
