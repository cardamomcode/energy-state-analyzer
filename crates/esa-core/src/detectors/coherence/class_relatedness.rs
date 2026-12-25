//! # Class relatedness
//!
//! Reports a file whose classes fall into several families with nothing connecting them: no
//! inheritance, no shared base, no reference in a signature or a body, and no naming pattern.

use super::collection::ClassInfo;
use super::finding;
use super::naming::{ANONYMOUS, looks_like_single_domain_by_names};
use super::reference_cohesion::leaf_texts;
use super::type_cohesion::collect_type_signals;
use super::union_find::UnionFind;
use crate::analyze::Document;
use crate::violation::{Severity, Violation};

/// More families than this make the finding high severity.
const MEDIUM_FAMILY_COUNT: usize = 2;

/// The index of the first class with this name.
fn class_named(classes: &[&ClassInfo], name: &str) -> Option<usize> {
    classes
        .iter()
        .position(|class| class.name.as_deref() == Some(name))
}

/// Join a class with each base that is another class of the file.
fn link_direct_inheritance(classes: &[&ClassInfo], families: &mut UnionFind) {
    for (index, class) in classes.iter().enumerate() {
        for base in class
            .base_names
            .iter()
            .filter_map(|base| class_named(classes, base))
        {
            families.union([index, base]);
        }
    }
}

/// Join classes that name the same base, whether or not the base is defined in the file — a file
/// of exception classes that all extend `Exception` is one family.
fn link_shared_base(classes: &[&ClassInfo], families: &mut UnionFind) {
    for (index, class) in classes.iter().enumerate() {
        for base in &class.base_names {
            let first_with_base = classes
                .iter()
                .position(|other| other.base_names.contains(base));
            if let Some(first) = first_with_base {
                families.union([first, index]);
            }
        }
    }
}

/// Join a class with each other class that one of its methods names in its signature.
fn link_type_cross_reference(
    document: &Document,
    classes: &[&ClassInfo],
    families: &mut UnionFind,
) {
    for (index, class) in classes.iter().enumerate() {
        let named_types = class
            .methods
            .iter()
            .flat_map(|method| collect_type_signals(method, document));
        for related in named_types
            .filter_map(|type_name| class_named(classes, &type_name))
            .filter(|related| *related != index)
        {
            families.union([index, related]);
        }
    }
}

/// Whether a class holds another in a field: the other's name is among the types its
/// declaration holds.
///
/// decision: only a class whose type is the file's own can be held. A field of a type from
/// elsewhere, such as a `String` beside `impl Show for String`, is vocabulary, not a relation
/// between two of the file's types.
fn holds(class: &ClassInfo, other: &ClassInfo) -> bool {
    match (&class.field_types, &other.field_types, &other.name) {
        (Some(held), Some(_), Some(name)) => held.contains(name),
        _ => false,
    }
}

/// Join a class with each other class whose name appears as a token anywhere in it: constructing
/// it, raising or catching it, calling its static members, holding it in a field, or declaring it
/// inside itself.
///
/// invariant: a field's type relates two classes in every language. Where the language declares
/// the fields outside the class node, the types that declaration holds stand in for the tokens.
/// decision: a name in a body is weaker evidence than one in a signature, but a reader still has
/// to follow it, and untyped code has no signatures to offer.
/// tradeoff: tokens are matched by text, so a local or an attribute of the same name also joins;
/// that errs toward staying quiet.
fn link_body_reference(document: &Document, classes: &[&ClassInfo], families: &mut UnionFind) {
    for (index, class) in classes.iter().enumerate() {
        let mentioned = leaf_texts(class.node, document.parsed);
        for (other_index, other) in classes.iter().enumerate() {
            let mentions_other = other
                .name
                .as_ref()
                .is_some_and(|name| mentioned.contains(name));
            if other_index != index && (mentions_other || holds(class, other)) {
                families.union([index, other_index]);
            }
        }
    }
}

/// The classes, as indices, grouped into families by the four relationship signals.
fn families_of(document: &Document, classes: &[&ClassInfo]) -> Vec<Vec<usize>> {
    let mut families = UnionFind::new(classes.len());
    link_direct_inheritance(classes, &mut families);
    link_shared_base(classes, &mut families);
    link_type_cross_reference(document, classes, &mut families);
    link_body_reference(document, classes, &mut families);
    families.groups()
}

/// Whether every class has a name and the names share a first or last word.
fn names_share_a_domain(classes: &[&ClassInfo], min_share: f64) -> bool {
    let names: Vec<String> = classes
        .iter()
        .filter_map(|class| class.name.clone())
        .collect();
    names.len() == classes.len() && looks_like_single_domain_by_names(&names, min_share)
}

/// The families as `{A, B} vs {C}`, largest first.
fn family_description(families: &[Vec<usize>], classes: &[&ClassInfo]) -> String {
    let mut named: Vec<Vec<&str>> = families
        .iter()
        .map(|family| {
            family
                .iter()
                .map(|index| classes[*index].name.as_deref().unwrap_or(ANONYMOUS))
                .collect()
        })
        .collect();
    named.sort_by_key(|family| std::cmp::Reverse(family.len()));
    let described: Vec<String> = named
        .iter()
        .map(|family| format!("{{{}}}", family.join(", ")))
        .collect();
    described.join(" vs ")
}

/// The finding for a file whose classes form two or more unrelated families, at the first class;
/// high severity for more than two families.
///
/// decision: there is no minimum number of classes. A class is a much stronger unit than a
/// function, so two unrelated classes are already worth reporting.
/// decision: a naming pattern shared by the class names unifies the file even when the
/// relationship signals leave several families. Unconnected classes are missing evidence, not
/// measured diversity, so they do not outrank naming.
pub fn check(document: &Document, classes: &[&ClassInfo]) -> Option<Violation> {
    let families = families_of(document, classes);
    let unrelated = families.len() > 1
        && !names_share_a_domain(classes, document.options.coherence.single_domain_name_share);
    unrelated.then(|| {
        let severity = Severity::high_over(families.len(), MEDIUM_FAMILY_COUNT);
        let message = format!(
            "File coherence warning: {} classes in one file split into {} unrelated groups: {}. These share no inheritance, type relationship, reference to one another, or naming pattern — each group likely belongs in its own file.",
            classes.len(),
            families.len(),
            family_description(&families, classes)
        );
        finding(document, classes.first().map(|class| class.node), severity, message)
    })
}
