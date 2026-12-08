//! # Type cohesion
//!
//! Decides from type annotations whether a set of callables works on one small vocabulary of
//! types. It compares type names as text; nothing is resolved.

use std::collections::{BTreeMap, BTreeSet};

use crate::analyze::Document;
use crate::languages::{CallableView, GenericBrackets};
use crate::text::js_trim;

/// Type names that describe a value's shape and not the domain a function works on.
///
/// decision: these are left out altogether. Many functions of a functional module take a callback
/// beside their real domain type, and counted, `Callable` would outvote that type.
const NON_DOMAIN_BASE_TYPES: [&str; 6] = ["Callable", "Function", "Any", "None", "Unit", "void"];

/// Type names every program uses, which say nothing about a function's domain.
///
/// decision: one list for all languages, because type names are compared as text.
const BUILT_IN_VALUE_TYPES: [&str; 58] = [
    "str",
    "string",
    "String",
    "std::string",
    "char",
    "Char",
    "bytes",
    "binary",
    "int",
    "Int",
    "integer",
    "long",
    "Long",
    "short",
    "byte",
    "uint",
    "bigint",
    "size_t",
    "int8",
    "int16",
    "int32",
    "int64",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "float",
    "Float",
    "double",
    "Double",
    "decimal",
    "number",
    "f32",
    "f64",
    "bool",
    "Bool",
    "boolean",
    "Boolean",
    "unit",
    "obj",
    "object",
    "Object",
    "unknown",
    "never",
    "undefined",
    "null",
];
/// The prefix of a conventional generic parameter name such as `TSource`.
const TYPE_PARAMETER_PREFIX: char = 'T';

fn is_built_in(name: &str) -> bool {
    BUILT_IN_VALUE_TYPES.contains(&name)
}

fn is_word_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn is_identifier(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(is_word_character)
}

/// Whether a name follows a generic type parameter convention: one capital letter (`T`, `K`), or
/// `T` followed by a capitalized word or by digits, with an optional leading underscore
/// (`TSource`, `_T1`, `_T`).
fn is_type_parameter_name(name: &str) -> bool {
    let single_capital = name.len() == 1 && name.chars().all(|c| c.is_ascii_uppercase());
    let rest = name
        .strip_prefix('_')
        .unwrap_or(name)
        .strip_prefix(TYPE_PARAMETER_PREFIX);
    let prefixed = rest.is_some_and(|rest| {
        let capitalized_word = rest.starts_with(|c: char| c.is_ascii_uppercase())
            && rest.chars().all(is_word_character);
        capitalized_word || rest.chars().all(|c| c.is_ascii_digit())
    });
    single_capital || prefixed
}

/// The comparable base name of a type as written: its text before the first generic bracket,
/// when that is a plain name, optionally qualified with `.` or `::`.
///
/// invariant: `None` for a function type, a tuple, a pointer, or other punctuation, for the
/// non-domain names, and for generic parameter names — none of them says which domain type a
/// function works on.
/// tradeoff: a wrapper generic reduces to the wrapper (`Optional[str]` is `Optional`), which
/// keeps this text-based and the same for every language at the cost of hiding the wrapped type.
pub fn base_type_name(type_text: &str, brackets: GenericBrackets) -> Option<String> {
    let trimmed = js_trim(type_text);
    let head = js_trim(
        trimmed
            .find(brackets.open)
            .map_or(trimmed, |open| &trimmed[..open]),
    );
    let qualified_name = !head.is_empty() && head.replace("::", ".").split('.').all(is_identifier);
    let is_domain = !NON_DOMAIN_BASE_TYPES.contains(&head) && !is_type_parameter_name(head);
    (qualified_name && is_domain).then(|| head.to_owned())
}

/// The distinct base types a callable names in its typed parameters and its return type. Empty
/// when it has no usable annotation: that is no data, not a different type.
pub fn collect_type_signals(callable: &CallableView, document: &Document) -> BTreeSet<String> {
    let language = document.language;
    let parameter_types = callable
        .parameters
        .iter()
        .filter_map(|parameter| (language.typed_parameter)(*parameter, document.parsed))
        .map(|typed| typed.type_name);
    let return_type = (language.return_type)(callable.return_type_root, document.parsed);
    parameter_types
        .chain(return_type)
        .filter_map(|type_text| base_type_name(&type_text, language.generic_brackets))
        .collect()
}

/// A verdict on measured types: whether they are cohesive, how many distinct types were counted,
/// and each type with the number of callables naming it, most used first and ties by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasuredTypeCohesion {
    pub cohesive: bool,
    pub distinct_types: usize,
    pub usage: Vec<(String, usize)>,
}

/// What the annotations say about a set of callables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeCohesion {
    /// Too few callables are annotated to trust the signal; callers fall back to names.
    InsufficientData,
    Measured(MeasuredTypeCohesion),
}

/// The most distinct types per typed callable that still counts as cohesive, and the least share
/// of callables that must have a usable annotation for a verdict.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiversityThresholds {
    pub max_diversity_ratio: f64,
    pub min_coverage: f64,
}

/// The thresholds for free functions: the shared ones, and the share of annotated functions one
/// domain type must reach to carry the module alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FunctionCohesionThresholds {
    pub diversity: DiversityThresholds,
    pub dominant_type_share: f64,
}

/// How many of a whole have some property.
struct Share {
    part: usize,
    whole: usize,
}

impl Share {
    /// The part as a fraction of the whole; zero for an empty whole.
    fn fraction(&self) -> f64 {
        if self.whole == 0 {
            0.0
        } else {
            self.part as f64 / self.whole as f64
        }
    }
}

fn usage_of(type_sets: &[BTreeSet<String>]) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in type_sets.iter().flatten() {
        *counts.entry(name).or_default() += 1;
    }
    let mut usage: Vec<(String, usize)> = counts
        .into_iter()
        .map(|(name, count)| (name.to_owned(), count))
        .collect();
    usage.sort_by(|(first_name, first), (second_name, second)| {
        second.cmp(first).then_with(|| first_name.cmp(second_name))
    });
    usage
}

/// Cohesive when there are few distinct types per typed callable.
fn ratio_verdict(type_sets: &[BTreeSet<String>], max_diversity_ratio: f64) -> MeasuredTypeCohesion {
    let usage = usage_of(type_sets);
    MeasuredTypeCohesion {
        cohesive: Share {
            part: usage.len(),
            whole: type_sets.len(),
        }
        .fraction()
            <= max_diversity_ratio,
        distinct_types: usage.len(),
        usage,
    }
}

/// The cohesion of callables that are each their own responsibility, such as a class's methods.
///
/// decision: cohesion is a diversity ratio — distinct base types per typed callable — and not
/// "one type dominates", because a module may reuse a small related vocabulary in which no single
/// type has the majority.
pub fn type_cohesion_result(
    callables: &[&CallableView],
    document: &Document,
    thresholds: DiversityThresholds,
) -> TypeCohesion {
    let typed: Vec<BTreeSet<String>> = callables
        .iter()
        .map(|callable| collect_type_signals(callable, document))
        .filter(|types| !types.is_empty())
        .collect();
    let coverage = Share {
        part: typed.len(),
        whole: callables.len(),
    }
    .fraction();
    if coverage < thresholds.min_coverage {
        TypeCohesion::InsufficientData
    } else {
        TypeCohesion::Measured(ratio_verdict(&typed, thresholds.max_diversity_ratio))
    }
}

/// Cohesive by domain types alone: few of them per annotated function, or one that most annotated
/// functions name.
fn domain_verdict(
    annotated: &[BTreeSet<String>],
    thresholds: FunctionCohesionThresholds,
) -> MeasuredTypeCohesion {
    let domains: Vec<BTreeSet<String>> = annotated
        .iter()
        .map(|types| {
            types
                .iter()
                .filter(|name| !is_built_in(name))
                .cloned()
                .collect()
        })
        .collect();
    let usage = usage_of(&domains);
    let dominant = usage.first().map_or(0, |(_, count)| *count);
    MeasuredTypeCohesion {
        cohesive: Share {
            part: usage.len(),
            whole: annotated.len(),
        }
        .fraction()
            <= thresholds.diversity.max_diversity_ratio
            || Share {
                part: dominant,
                whole: annotated.len(),
            }
            .fraction()
                >= thresholds.dominant_type_share,
        distinct_types: usage.len(),
        usage,
    }
}

/// The cohesion of free functions, each given with every spelling of it.
///
/// decision: the spellings of one function pool their types. Overloads are one operation on one
/// type family, and reading only the first spelling hides the type the family is built around.
/// decision: where enough functions name a domain type, only domain types are evidence, so a
/// function over built-in values adds no domain. Counting `string`, `int`, and `unit` as three
/// domains made ordinary signatures look diverse.
/// decision: one domain type named by most annotated functions makes the module cohesive whatever
/// the ratio says; the other types are its vocabulary, not separate domains.
/// decision: where too few functions name a domain type, every type counts, built-in ones
/// included. A module of forty string functions is then cohesive, and a file of unrelated helpers
/// over strings, bytes, numbers, and flags is diverse.
pub fn type_cohesion_of_responsibilities(
    responsibilities: &[Vec<&CallableView>],
    document: &Document,
    thresholds: FunctionCohesionThresholds,
) -> TypeCohesion {
    let annotated: Vec<BTreeSet<String>> = responsibilities
        .iter()
        .map(|spellings| {
            spellings
                .iter()
                .flat_map(|callable| collect_type_signals(callable, document))
                .collect::<BTreeSet<String>>()
        })
        .filter(|types| !types.is_empty())
        .collect();
    let domain_typed = annotated
        .iter()
        .filter(|types| types.iter().any(|name| !is_built_in(name)))
        .count();
    let min_coverage = thresholds.diversity.min_coverage;
    let covered = |part: usize| {
        Share {
            part,
            whole: responsibilities.len(),
        }
        .fraction()
    };
    if covered(annotated.len()) < min_coverage {
        TypeCohesion::InsufficientData
    } else if covered(domain_typed) < min_coverage {
        TypeCohesion::Measured(ratio_verdict(
            &annotated,
            thresholds.diversity.max_diversity_ratio,
        ))
    } else {
        TypeCohesion::Measured(domain_verdict(&annotated, thresholds))
    }
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: GenericBrackets = GenericBrackets {
        open: "[",
        close: "]",
    };

    fn base(type_text: &str) -> Option<String> {
        base_type_name(type_text, SQUARE)
    }

    #[test]
    fn a_base_type_is_the_plain_name_before_the_generic_arguments() {
        assert_eq!(base(" Iterable[_TSource] ").as_deref(), Some("Iterable"));
        assert_eq!(base("pkg.Money").as_deref(), Some("pkg.Money"));
        assert_eq!(base("std::string").as_deref(), Some("std::string"));
        assert_eq!(base("int").as_deref(), Some("int"));
    }

    #[test]
    fn shapes_non_domain_names_and_type_parameters_are_no_base_type() {
        for text in [
            "",
            "(x: T) => U",
            "int * string",
            "int | None",
            "a..b",
            "Callable[[int], str]",
            "None",
            "T",
            "K",
            "_T",
            "T1",
            "TSource",
            "_TState",
        ] {
            assert_eq!(base(text), None, "{text}");
        }
        assert_eq!(base("Token").as_deref(), Some("Token"));
        assert_eq!(base("Tree").as_deref(), Some("Tree"));
    }

    fn sets(lists: &[&[&str]]) -> Vec<BTreeSet<String>> {
        lists
            .iter()
            .map(|list| list.iter().map(|name| (*name).to_owned()).collect())
            .collect()
    }

    #[test]
    fn usage_lists_the_most_used_type_first_and_ties_by_name() {
        let usage = usage_of(&sets(&[&["b", "a"], &["b"], &["c", "a"]]));
        assert_eq!(
            usage,
            [
                ("a".to_owned(), 2),
                ("b".to_owned(), 2),
                ("c".to_owned(), 1)
            ]
        );
    }

    #[test]
    fn the_ratio_verdict_compares_distinct_types_with_typed_callables() {
        let few = ratio_verdict(&sets(&[&["a"], &["a"], &["a", "b"], &["b"], &["a"]]), 0.4);
        let many = ratio_verdict(&sets(&[&["a"], &["b"], &["c"]]), 0.4);
        assert!(few.cohesive && few.distinct_types == 2);
        assert!(!many.cohesive && many.distinct_types == 3);
    }

    #[test]
    fn a_dominant_domain_type_carries_a_diverse_module() {
        let thresholds = FunctionCohesionThresholds {
            diversity: DiversityThresholds {
                max_diversity_ratio: 0.4,
                min_coverage: 0.5,
            },
            dominant_type_share: 0.7,
        };
        let dominated = domain_verdict(
            &sets(&[
                &["Map", "Key"],
                &["Map", "Option"],
                &["Map", "int"],
                &["Map", "Iter"],
            ]),
            thresholds,
        );
        let scattered = domain_verdict(&sets(&[&["A", "str"], &["B"], &["C", "int"]]), thresholds);

        assert!(dominated.cohesive && dominated.distinct_types == 4);
        assert!(!scattered.cohesive && scattered.distinct_types == 3);
    }
}
