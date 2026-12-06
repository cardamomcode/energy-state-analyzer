//! # God class
//!
//! Reports one class whose methods span too many unrelated types: a single type carrying several
//! responsibilities. It is the class-level counterpart of function sprawl, with the logic
//! inverted — there cohesion exempts a file, here diversity triggers the finding.
//!
//! decision: a value type with a large but cohesive API, such as a tagged union of combinators
//! over one domain type, is not a god class. Its type diversity stays low whatever its method
//! count, so a count alone never reports.

use super::collection::ClassInfo;
use super::count;
use super::finding;
use super::type_cohesion::{DiversityThresholds, TypeCohesion, type_cohesion_result};
use crate::analyze::Document;
use crate::languages::CallableView;
use crate::violation::{Severity, Violation};

/// A class that is a god class: how many methods it has and how many distinct types they span.
struct Candidate<'c, 'tree> {
    class: &'c ClassInfo<'tree>,
    method_count: usize,
    distinct_types: usize,
}

/// The candidate for one class, when it has more methods than allowed, at least one of them an
/// instance method, and measured type diversity.
///
/// decision: an all-static class is a namespace of functions; it has no object whose
/// responsibilities could compete.
/// invariant: a class with too few annotated methods for a verdict is never a candidate.
fn candidate<'c, 'tree>(
    document: &Document,
    class: &'c ClassInfo<'tree>,
) -> Option<Candidate<'c, 'tree>> {
    let options = &document.options.coherence;
    let methods: Vec<&CallableView> = class.methods.iter().collect();
    let has_instance_method = methods
        .iter()
        .any(|method| !(document.language.is_static_method)(method.anchor, document.parsed));
    if count(methods.len()) <= options.god_class_method_count_medium || !has_instance_method {
        return None;
    }
    let thresholds = DiversityThresholds {
        max_diversity_ratio: options.max_type_diversity_ratio,
        min_coverage: options.min_typed_coverage,
    };
    match type_cohesion_result(&methods, document, thresholds) {
        TypeCohesion::Measured(measured) if !measured.cohesive => Some(Candidate {
            class,
            method_count: methods.len(),
            distinct_types: measured.distinct_types,
        }),
        _ => None,
    }
}

/// The finding for the god class with the most methods, the first of them on a tie, at the class;
/// high severity above the high method count.
pub fn check(document: &Document, classes: &[&ClassInfo]) -> Option<Violation> {
    let candidates = classes
        .iter()
        .filter_map(|class| candidate(document, class));
    let worst = candidates.reduce(|worst, next| {
        if next.method_count > worst.method_count {
            next
        } else {
            worst
        }
    })?;
    let severity =
        if count(worst.method_count) > document.options.coherence.god_class_method_count_high {
            Severity::High
        } else {
            Severity::Medium
        };
    let message = format!(
        "File coherence warning: this class has {} methods spanning {} unrelated types. Its methods touch too many distinct concerns to be one responsibility — consider splitting it, or confirm these are one cohesive API (e.g. a tagged union of combinators over a single domain type).",
        worst.method_count, worst.distinct_types
    );
    Some(finding(document, Some(worst.class.node), severity, message))
}
