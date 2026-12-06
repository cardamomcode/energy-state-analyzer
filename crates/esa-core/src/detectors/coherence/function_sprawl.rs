//! # Function sprawl
//!
//! Reports a file, or a named module inside it, with too many free functions that do not belong
//! together: they neither reference one another, nor share a type vocabulary, nor share a naming
//! pattern.

use esa_grammars::Node;

use super::naming::{is_utils_file_name, looks_like_single_domain};
use super::reference_cohesion::{largest_group_share, reference_groups};
use super::type_cohesion::{
    DiversityThresholds, FunctionCohesionThresholds, MeasuredTypeCohesion, TypeCohesion,
    type_cohesion_of_responsibilities,
};
use super::{count, finding};
use crate::analyze::Document;
use crate::languages::CallableView;
use crate::violation::{Severity, Violation};

/// Groups of functions a message names before it trails off.
const MAX_GROUPS_SHOWN: usize = 2;
/// Names listed for one group before the rest are elided.
const MAX_NAMES_SHOWN: usize = 4;
/// Base types named in a type-diversity message.
const MAX_TYPES_SHOWN: usize = 3;
const ANONYMOUS: &str = "(anonymous)";

/// The name a message uses for a callable.
pub fn display_name<'a>(callable: &'a CallableView) -> &'a str {
    callable.binding_name.as_deref().unwrap_or(ANONYMOUS)
}

/// Where a set of functions comes apart: the groups that reference one another, and how many
/// functions reference none of the others.
///
/// decision: a finding names the groups, so a reader can judge it without repeating the analysis.
fn group_evidence(groups: &[Vec<&CallableView>]) -> String {
    let describe = |group: &&Vec<&CallableView>| {
        let mut names: Vec<&str> = group
            .iter()
            .take(MAX_NAMES_SHOWN)
            .map(|callable| display_name(callable))
            .collect();
        if group.len() > MAX_NAMES_SHOWN {
            names.push("…");
        }
        format!("{{{}}}", names.join(", "))
    };
    let collaborating: Vec<&Vec<&CallableView>> =
        groups.iter().filter(|group| group.len() > 1).collect();
    let standalone = groups.len() - collaborating.len();
    if collaborating.is_empty() {
        return "None of them reference one another.".to_owned();
    }
    let largest: Vec<String> = collaborating
        .iter()
        .take(MAX_GROUPS_SHOWN)
        .map(describe)
        .collect();
    let alone = if standalone == 0 {
        String::new()
    } else {
        format!(", and {standalone} stand alone")
    };
    format!(
        "They form {} groups that never reference one another; the largest are {}{alone}.",
        groups.len(),
        largest.join(" and ")
    )
}

/// The types a diverse set of functions names most.
fn type_evidence(measured: &MeasuredTypeCohesion) -> String {
    let named: Vec<String> = measured
        .usage
        .iter()
        .take(MAX_TYPES_SHOWN)
        .map(|(name, count)| format!("{name} ×{count}"))
        .collect();
    named.join(", ")
}

/// The functions grouped by name, in source order of each name's first function; an unnamed
/// function is a group of its own.
///
/// decision: free functions that share a name are one responsibility written several times —
/// `@overload` stubs beside their implementation, overloads, arities, or the branches of a
/// conditional definition. Counted singly, one overloaded function read as sprawl.
fn responsibilities<'a, 'tree>(
    functions: &[&'a CallableView<'tree>],
) -> Vec<Vec<&'a CallableView<'tree>>> {
    let mut grouped: Vec<Vec<&CallableView>> = Vec::new();
    for function in functions {
        let name = function
            .binding_name
            .as_deref()
            .filter(|name| !name.is_empty());
        let same_name = grouped
            .iter_mut()
            .find(|group| name.is_some() && group[0].binding_name.as_deref() == name);
        match same_name {
            Some(group) => group.push(function),
            None => grouped.push(vec![function]),
        }
    }
    grouped
}

/// The free functions of one scope: a file, or a named module inside it.
struct FunctionScope<'a, 'tree> {
    /// Every spelling of each responsibility.
    responsibilities: Vec<Vec<&'a CallableView<'tree>>>,
    /// The first spelling of each responsibility, which stands for it in counts and names.
    functions: Vec<&'a CallableView<'tree>>,
    /// The word a message uses for the scope.
    noun: &'static str,
}

/// The nearest named module that encloses a callable, or `None` at file level.
fn enclosing_module<'tree>(
    document: &Document,
    callable: &CallableView<'tree>,
) -> Option<Node<'tree>> {
    let module_kinds = document.language.module_scope_kinds;
    std::iter::successors(callable.anchor.parent(), |node| node.parent())
        .find(|node| module_kinds.contains(&node.kind()))
}

/// A file's free functions split into the file's own and those of each named module, in source
/// order of each scope's first function.
///
/// decision: a named module is a grouping the author already made, as a class is, so its
/// functions are judged together and apart from the rest of the file. Functions of the same name
/// merge within a scope only.
fn function_scopes<'a, 'tree>(
    document: &Document,
    functions: &[&'a CallableView<'tree>],
) -> Vec<FunctionScope<'a, 'tree>> {
    let mut by_module: Vec<(Option<Node>, Vec<&CallableView>)> = Vec::new();
    for function in functions {
        let module = enclosing_module(document, function);
        match by_module.iter_mut().find(|(known, _)| *known == module) {
            Some((_, members)) => members.push(function),
            None => by_module.push((module, vec![function])),
        }
    }
    by_module
        .into_iter()
        .map(|(module, members)| {
            let grouped = responsibilities(&members);
            FunctionScope {
                functions: grouped.iter().map(|spellings| spellings[0]).collect(),
                responsibilities: grouped,
                noun: if module.is_some() { "module" } else { "file" },
            }
        })
        .collect()
}

/// What the check learned about a scope that failed every cohesion test.
struct SprawlEvidence<'s, 'a, 'tree> {
    scope: &'s FunctionScope<'a, 'tree>,
    groups: Vec<Vec<&'a CallableView<'tree>>>,
    /// The measurement when the types were found diverse; `None` when too few were annotated.
    diverse: Option<MeasuredTypeCohesion>,
    /// The file's own name says it is a grab-bag.
    admits_grab_bag: bool,
}

fn sprawl_message(evidence: &SprawlEvidence) -> String {
    let (functions, noun) = (evidence.scope.functions.len(), evidence.scope.noun);
    let groups = group_evidence(&evidence.groups);
    match &evidence.diverse {
        Some(diverse) => format!(
            "File coherence warning: {functions} functions in one {noun} spanning {} unrelated types (most used: {}). {groups} Move each group next to the type it works on; an arbitrary split only relocates the coupling.",
            diverse.distinct_types,
            type_evidence(diverse)
        ),
        None => format!(
            "File coherence warning: {functions} functions in one {noun}. {groups} If the groups belong to distinct domains, move them into existing cohesive modules; a new file only helps if it does not relocate the same imports and coupling."
        ),
    }
}

/// decision: high severity needs positive evidence of a grab-bag — measured type diversity, or a
/// file name that admits it. A large count without a shared naming pattern is only missing
/// evidence of cohesion and stays medium however large it is.
fn sprawl_severity(document: &Document, evidence: &SprawlEvidence) -> Severity {
    let positive_evidence = evidence.diverse.is_some() || evidence.admits_grab_bag;
    let many =
        count(evidence.scope.functions.len()) > document.options.coherence.high_function_count;
    if many && positive_evidence {
        Severity::High
    } else {
        Severity::Medium
    }
}

/// The finding for one scope with more functions than allowed that no cohesion signal unifies.
///
/// decision: a helper file name (`utils`, `helpers`, `common`) lowers the allowed count and
/// overrides every cohesion signal — a module that admits to being a grab-bag in its own name
/// does not argue its way out.
/// decision: functions that mostly reference one another are one unit factored into steps, which
/// outranks both type diversity and naming.
/// decision: a confirmed type verdict is authoritative either way; names are consulted only when
/// too few functions are annotated. A shared name prefix does not override measured diversity.
fn scope_finding(document: &Document, scope: &FunctionScope) -> Option<Violation> {
    let options = &document.options.coherence;
    let is_utils_file = is_utils_file_name(document.file_name);
    let allowed = if is_utils_file {
        options.utils_file_function_count
    } else {
        options.generic_function_count
    };
    if count(scope.functions.len()) <= allowed {
        return None;
    }
    let thresholds = FunctionCohesionThresholds {
        diversity: DiversityThresholds {
            max_diversity_ratio: options.max_type_diversity_ratio,
            min_coverage: options.min_typed_coverage,
        },
        dominant_type_share: options.single_domain_name_share,
    };
    let types = type_cohesion_of_responsibilities(&scope.responsibilities, document, thresholds);
    let groups = reference_groups(&scope.functions, document.parsed);
    let cohesive_by_type_or_name = match &types {
        TypeCohesion::Measured(measured) => measured.cohesive,
        TypeCohesion::InsufficientData => {
            looks_like_single_domain(&scope.functions, options.single_domain_name_share)
        }
    };
    let single_domain = !is_utils_file
        && (largest_group_share(&groups) >= options.single_domain_name_share
            || cohesive_by_type_or_name);
    if single_domain {
        return None;
    }
    let diverse = match types {
        TypeCohesion::Measured(measured) if !measured.cohesive => Some(measured),
        _ => None,
    };
    let evidence = SprawlEvidence {
        scope,
        groups,
        diverse,
        admits_grab_bag: is_utils_file,
    };
    // The first function of the scope: a count has no single worst offender, but this lands the
    // reader inside the code.
    let anchor = scope.functions.first().map(|function| function.anchor);
    Some(finding(
        document,
        anchor,
        sprawl_severity(document, &evidence),
        sprawl_message(&evidence),
    ))
}

/// The function-count finding of a file: that of the scope with the most functions that fails
/// every cohesion test.
///
/// invariant: at most one finding per file, however many named modules it holds.
pub fn check(document: &Document, functions: &[&CallableView]) -> Option<Violation> {
    let mut scopes = function_scopes(document, functions);
    scopes.sort_by_key(|scope| std::cmp::Reverse(scope.functions.len()));
    scopes
        .iter()
        .find_map(|scope| scope_finding(document, scope))
}
