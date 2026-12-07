//! # Detectors
//!
//! Each detector is a pure function from one parsed document to the findings of one rule family.

pub mod callables;
pub mod cognitive;
pub mod coherence;
pub mod cyclomatic;
pub mod error_shadowing;
pub mod inversion;
pub mod logical_control_flow;
pub mod magic_number;
pub mod magic_string;
pub mod match_opportunity;
pub mod nesting;
pub mod opaque_boolean;
pub mod oversized_branch;
pub mod parameter_count;
pub mod parse_dont_validate;
pub mod primitive_obsession;
mod stringly_typed;
#[cfg(test)]
pub mod test_support;

use crate::analyze::Document;
use crate::violation::{Rule, Violation};

/// One detector: the rules it reports and the function that runs it.
///
/// invariant: a detector runs when any of its rules is switched on, and one with several rules
/// leaves out the findings of those that are off.
pub struct Detector {
    pub rules: &'static [Rule],
    pub run: fn(&Document) -> Vec<Violation>,
}

/// The detectors in the order their findings appear in a result.
///
/// invariant: this order is part of the report contract: primitive obsession,
/// parse-don't-validate, opaque boolean, logical control flow, match opportunity, inversion, error
/// shadowing, oversized branch, parameter count, magic string, magic number, coherence, cognitive, cyclomatic, and
/// nesting. A new detector is placed where its findings should appear among these.
pub const DETECTORS: [Detector; 15] = [
    Detector {
        rules: &[Rule::PrimitiveObsession],
        run: primitive_obsession::primitive_obsession,
    },
    Detector {
        rules: &[Rule::ParseDontValidate],
        run: parse_dont_validate::parse_dont_validate,
    },
    Detector {
        rules: &[Rule::OpaqueBoolean],
        run: opaque_boolean::opaque_boolean,
    },
    Detector {
        rules: &[Rule::LogicalControlFlow],
        run: logical_control_flow::logical_control_flow,
    },
    Detector {
        rules: &[Rule::MatchOpportunity],
        run: match_opportunity::match_opportunity,
    },
    Detector {
        rules: &[Rule::Inversion],
        run: inversion::inversion,
    },
    Detector {
        rules: &[
            Rule::ErrorShadowing,
            Rule::RecoveryDominance,
            Rule::OversizedRecoveryBlock,
        ],
        run: error_shadowing::error_shadowing,
    },
    Detector {
        rules: &[Rule::OversizedBranch],
        run: oversized_branch::oversized_branch,
    },
    Detector {
        rules: &[Rule::Parameters],
        run: parameter_count::parameter_count,
    },
    Detector {
        rules: &[Rule::Magic],
        run: magic_string::magic_string,
    },
    Detector {
        rules: &[Rule::Magic],
        run: magic_number::magic_number,
    },
    Detector {
        rules: &[Rule::Coherence],
        run: coherence::coherence,
    },
    Detector {
        rules: &[Rule::Cognitive],
        run: cognitive::cognitive,
    },
    Detector {
        rules: &[Rule::Complexity],
        run: cyclomatic::cyclomatic,
    },
    Detector {
        rules: &[Rule::Nesting],
        run: nesting::nesting,
    },
];
