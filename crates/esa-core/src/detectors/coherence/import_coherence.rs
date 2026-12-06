//! # Import coherence
//!
//! Reports what a file's imports say about its dependencies: one module supplying very many
//! names, wildcard imports, and too many distinct modules.

use std::cmp::Reverse;

use esa_grammars::Grammar;

use super::collection::ImportSite;
use super::{count, finding};
use crate::analyze::Document;
use crate::languages::{ImportBinding, ImportInfo, ImportKind};
use crate::options::CoherenceOptions;
use crate::text::utf16_order;
use crate::violation::{Severity, Violation};

/// Kotlin's one-declaration-per-import style needs a higher member fan-out bar.
const KOTLIN_MEMBER_IMPORT_FAN_OUT: i64 = 30;
/// A fan-out or sibling count this many times its bar is high severity.
const HIGH_SEVERITY_MULTIPLE: i64 = 2;
/// Parent modules named in a breadth message.
const MAX_FAMILIES_SHOWN: usize = 3;
/// The separator of a nested member path in a Rust use tree.
const PATH_SEPARATOR: &str = "::";
/// Characters that separate the parts of an import source.
const SOURCE_SEPARATORS: [char; 3] = ['.', '/', ':'];

/// Each distinct value with how often it occurs, in order of first occurrence.
fn count_by<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Vec<(T, i64)> {
    let mut counts: Vec<(T, i64)> = Vec::new();
    for value in values {
        match counts.iter_mut().find(|(known, _)| *known == value) {
            Some((_, occurrences)) => *occurrences += 1,
            None => counts.push((value, 1)),
        }
    }
    counts
}

/// The first of the most frequent values that occur at least `at_least` times.
fn most_frequent<T: PartialEq>(
    values: impl IntoIterator<Item = T>,
    at_least: i64,
) -> Option<(T, i64)> {
    let mut frequent: Vec<(T, i64)> = count_by(values)
        .into_iter()
        .filter(|(_, occurrences)| *occurrences >= at_least)
        .collect();
    frequent.sort_by_key(|(_, occurrences)| Reverse(*occurrences));
    frequent.into_iter().next()
}

/// The module that supplies an imported member.
///
/// decision: a Rust use tree records a nested member with its path (`b::X` from `a`), so the
/// supplying module is the source extended by that path. A plain name comes from the source.
fn supplying_module(source: &str, binding: &ImportBinding) -> String {
    match binding.imported_name.rfind(PATH_SEPARATOR) {
        Some(separator) => format!(
            "{source}{PATH_SEPARATOR}{}",
            &binding.imported_name[..separator]
        ),
        None => source.to_owned(),
    }
}

/// The module supplying the most distinct member names, with that number, when it reaches the
/// threshold.
///
/// decision: a name imported again, for example by a function-local import repeated in several
/// functions, adds no vocabulary, so each name counts once per module.
fn widest_member_fan_out(imports: &[&ImportInfo], threshold: i64) -> Option<(String, i64)> {
    let mut members: Vec<(String, &str)> = Vec::new();
    for import in imports
        .iter()
        .filter(|import| import.kind == ImportKind::Members)
    {
        for binding in &import.bindings {
            let member = (
                supplying_module(&import.source, binding),
                binding.imported_name.as_str(),
            );
            if !members.contains(&member) {
                members.push(member);
            }
        }
    }
    most_frequent(members.into_iter().map(|(module, _)| module), threshold)
}

/// The finding for the module that supplies the most imported names, at the first import that
/// draws from it; high severity from twice the threshold.
fn member_fan_out_finding(
    document: &Document,
    sites: &[&ImportSite],
    threshold: i64,
) -> Option<Violation> {
    let imports: Vec<&ImportInfo> = sites.iter().map(|site| &site.info).collect();
    let (source, names) = widest_member_fan_out(&imports, threshold)?;
    let draws_from_source = |site: &&&ImportSite| {
        site.info
            .bindings
            .iter()
            .any(|binding| supplying_module(&site.info.source, binding) == source)
    };
    let severity = if names >= HIGH_SEVERITY_MULTIPLE * threshold {
        Severity::High
    } else {
        Severity::Medium
    };
    let message = format!(
        "Import member fan-out: {names} declarations from {source} enter this file's local vocabulary. This is a broad API surface even though it is one dependency; review whether it is an intentional composition boundary, otherwise depend on a smaller cohesive API. Do not replace explicit imports with a wildcard import."
    );
    Some(finding(
        document,
        sites.iter().find(draws_from_source).map(|site| site.node),
        severity,
        message,
    ))
}

/// A medium finding at the first wildcard import, naming every scope the wildcards open.
fn wildcard_finding(document: &Document, sites: &[&ImportSite]) -> Option<Violation> {
    let wildcards: Vec<&&ImportSite> = sites
        .iter()
        .filter(|site| site.info.kind == ImportKind::Wildcard)
        .collect();
    let first = wildcards.first()?;
    let sources: Vec<&str> = count_by(wildcards.iter().map(|site| site.info.source.as_str()))
        .into_iter()
        .map(|(source, _)| source)
        .collect();
    let message = format!(
        "Import scope pollution: a wildcard import makes an entire external scope available without qualification ({}). Prefer explicit imports so symbol origins and collisions remain visible.",
        sources.join(", ")
    );
    Some(finding(
        document,
        Some(first.node),
        Severity::Medium,
        message,
    ))
}

/// The parent a dotted, slashed, or `::`-separated source sits beneath, when it has one.
fn parent_of(source: &str) -> Option<&str> {
    let last_separator = source.rfind(SOURCE_SEPARATORS).filter(|index| *index > 0)?;
    Some(source[..last_separator].trim_end_matches(SOURCE_SEPARATORS))
        .filter(|parent| !parent.is_empty())
}

/// A sentence naming the parents that supply two or more of the dependencies, largest first;
/// empty when every dependency stands alone.
fn family_evidence(dependencies: &[&str]) -> String {
    let mut families: Vec<(&str, i64)> =
        count_by(dependencies.iter().filter_map(|source| parent_of(source)))
            .into_iter()
            .filter(|(_, members)| *members > 1)
            .collect();
    families.sort_by_key(|(_, members)| Reverse(*members));
    let named: Vec<String> = families
        .iter()
        .take(MAX_FAMILIES_SHOWN)
        .map(|(parent, members)| format!("{parent} ({members})"))
        .collect();
    if named.is_empty() {
        String::new()
    } else {
        format!(" Most come from {}.", named.join(", "))
    }
}

/// The parent namespace with the most opened F# siblings, when at least `threshold` are opened.
///
/// decision: an F# `open` brings a module's members into scope, so many opened siblings of one
/// parent are a name-resolution risk and not only breadth: their values can shadow one another.
fn most_opened_sibling_namespace<'a>(
    sources: &[&'a str],
    threshold: i64,
) -> Option<(&'a str, i64)> {
    let parents = sources.iter().filter_map(|source| {
        let last_dot = source
            .rfind('.')
            .filter(|index| *index > 0 && *index < source.len() - 1)?;
        Some(&source[..last_dot])
    });
    most_frequent(parents, threshold)
}

/// The distinct sources a file imports, and those of them outside the standard library, both in
/// the reference's string order.
struct Breadth<'a> {
    sources: Vec<&'a str>,
    dependencies: Vec<&'a str>,
}

/// The severity and message for how many sources a file draws from: F# sibling-open sprawl when
/// that explains the count, otherwise dependency breadth above the threshold.
///
/// decision: sibling opens and dependency breadth are one finding, because the opened siblings
/// are the breadth; reporting both would score one cause twice.
fn breadth_verdict(
    breadth: &Breadth,
    siblings: Option<(&str, i64)>,
    options: &CoherenceOptions,
) -> Option<(Severity, String)> {
    let dependency_count = count(breadth.dependencies.len());
    let breadth_severity = if dependency_count > options.high_import_breadth_threshold {
        Severity::High
    } else {
        Severity::Medium
    };
    match siblings {
        Some((namespace, sibling_count)) => {
            let many_siblings =
                sibling_count >= HIGH_SEVERITY_MULTIPLE * options.sibling_open_threshold;
            let message = format!(
                "Import scope sprawl: {} modules are opened, including {sibling_count} siblings beneath {namespace}. This is a name-resolution risk: opened values can shadow one another and their origin is unclear. Prefer explicit qualified access or a small named module alias; do not split a cohesive file merely to reduce the count.",
                breadth.sources.len()
            );
            Some((
                if many_siblings {
                    Severity::High
                } else {
                    breadth_severity
                },
                message,
            ))
        }
        None if dependency_count > options.import_breadth_threshold => {
            let message = format!(
                "Import sprawl: {dependency_count} distinct modules beyond the standard library create a broad dependency surface.{} This can mean the file has multiple responsibilities, or that one cohesive capability is exposed through too many sibling modules. Review repeated sibling imports first; introduce a focused facade only when those imports serve one capability, and don't split the file merely to reduce the count.",
                family_evidence(&breadth.dependencies)
            );
            Some((breadth_severity, message))
        }
        None => None,
    }
}

/// Every import finding of one group of imports: member fan-out, then scope pollution, then
/// breadth, each when it crosses its bar.
///
/// decision: the three are separate findings, because they have different causes and remedies;
/// reporting only the first would hide the others until it is fixed.
/// decision: breadth counts only sources outside the standard library. Fan-out and scope
/// pollution see every import.
/// invariant: the breadth finding is reported at the first import of the group.
pub fn check(document: &Document, sites: &[&ImportSite]) -> Vec<Violation> {
    let options = &document.options.coherence;
    let language = document.language;
    let mut sources: Vec<&str> = sites.iter().map(|site| site.info.source.as_str()).collect();
    sources.sort_by(|first, second| utf16_order(first, second));
    sources.dedup();
    let dependencies = sources
        .iter()
        .copied()
        .filter(|source| !(language.is_standard_library_import)(source))
        .collect();
    let siblings = (language.grammar == Grammar::FSharp)
        .then(|| most_opened_sibling_namespace(&sources, options.sibling_open_threshold))
        .flatten();
    let fan_out_threshold = if language.grammar == Grammar::Kotlin {
        KOTLIN_MEMBER_IMPORT_FAN_OUT
    } else {
        options.member_import_fan_out_threshold
    };
    let breadth = breadth_verdict(
        &Breadth {
            sources,
            dependencies,
        },
        siblings,
        options,
    )
    .map(|(severity, message)| {
        finding(
            document,
            sites.first().map(|site| site.node),
            severity,
            message,
        )
    });
    member_fan_out_finding(document, sites, fan_out_threshold)
        .into_iter()
        .chain(wildcard_finding(document, sites))
        .chain(breadth)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_is_what_precedes_the_last_separator() {
        assert_eq!(parent_of("a.b.c"), Some("a.b"));
        assert_eq!(parent_of("crate::a::B"), Some("crate::a"));
        assert_eq!(parent_of("./lib/x"), Some("./lib"));
        assert_eq!(parent_of("json"), None);
        assert_eq!(parent_of(".sibling"), None);
        assert_eq!(parent_of("..x"), None);
    }

    #[test]
    fn family_evidence_names_shared_parents_largest_first() {
        assert_eq!(
            family_evidence(&["a.x", "a.y", "b.x", "b.y", "b.z", "c.x", "d"]),
            " Most come from b (3), a (2)."
        );
        assert_eq!(family_evidence(&["a.x", "b.y", "c"]), "");
    }

    #[test]
    fn the_most_opened_sibling_namespace_needs_enough_siblings() {
        let sources = ["A.B.C", "A.B.D", "A.E", "F", ".G", "H."];
        assert_eq!(most_opened_sibling_namespace(&sources, 2), Some(("A.B", 2)));
        assert_eq!(most_opened_sibling_namespace(&sources, 3), None);
    }

    #[test]
    fn member_fan_out_counts_each_name_once_per_supplying_module() {
        let binding = |name: &str| ImportBinding {
            imported_name: name.to_owned(),
            local_name: name.to_owned(),
        };
        let members = |source: &str, names: &[&str]| ImportInfo {
            kind: ImportKind::Members,
            source: source.to_owned(),
            bindings: names.iter().map(|name| binding(name)).collect(),
        };
        let imports = [
            members("a", &["x", "y", "b::Z"]),
            members("a", &["x", "w"]),
            members("c", &["x"]),
        ];
        let borrowed: Vec<&ImportInfo> = imports.iter().collect();

        assert_eq!(
            widest_member_fan_out(&borrowed, 3),
            Some(("a".to_owned(), 3))
        );
        assert_eq!(widest_member_fan_out(&borrowed, 4), None);
    }
}
