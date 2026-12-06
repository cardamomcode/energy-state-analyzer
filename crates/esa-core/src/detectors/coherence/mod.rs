//! # Coherence
//!
//! The whole-file detector: it reports a file that has lost its single responsibility. Its checks
//! look at the file's imports, its free functions, its large functions, and its classes. A
//! finding has no hotspots; it is reported at the most actionable place — the first function, the
//! first large function, the class, or the import that causes it.
//!
//! Reading path: `collection` (what a file holds) → this file (which checks run) →
//! `import_coherence`, `function_sprawl`, `class_relatedness`, `god_class` (the checks) →
//! `type_cohesion`, `naming`, `reference_cohesion` (the cohesion signals they share).

mod class_relatedness;
mod collection;
mod function_sprawl;
mod god_class;
mod import_coherence;
mod naming;
mod reference_cohesion;
#[cfg(test)]
mod tests;
mod type_cohesion;
mod union_find;

use std::cmp::Reverse;
use std::collections::BTreeSet;

use esa_grammars::Node;

use self::collection::{ClassInfo, Collected, ImportSite, collect};
use crate::analyze::Document;
use crate::languages::{CallableView, ImportKind};
use crate::test_file::is_test_file;
use crate::traversal::{Step, named_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// Node kinds that hold commentary in one grammar or another.
const COMMENT_KINDS: [&str; 5] = [
    "comment",
    "line_comment",
    "block_comment",
    "multiline_comment",
    "xml_doc",
];
/// The longest functions named in a large-function message.
const MAX_FUNCTIONS_SHOWN: usize = 3;
/// The source of the import a Rust inline test module opens its parent with.
const PARENT_MODULE: &str = "super";

/// A count as the signed integer the options are expressed in.
fn count(items: usize) -> i64 {
    i64::try_from(items).unwrap_or(i64::MAX)
}

/// A coherence finding at the start of `anchor`, or at the top of the file when there is none.
fn finding(
    document: &Document,
    anchor: Option<Node>,
    severity: Severity,
    message: String,
) -> Violation {
    let start = anchor.map(|node| document.parsed.start_of(node));
    Violation {
        line: start.map_or(0, |start| start.line),
        column: start.map_or(0, |start| start.column),
        rule: Rule::Coherence,
        severity,
        message,
        hotspots: Vec::new(),
    }
}

/// Whether a node is a comment or a documentation string: text a reader skips when following the
/// code.
///
/// decision: a statement that is only a string literal is documentation. That is the Python
/// docstring, and no supported language gives such a statement work to do.
fn is_documentation(document: &Document, node: Node) -> bool {
    let kinds = &document.language.kinds;
    let kind = Some(node.kind());
    let is_bare_string =
        || matches!(named_children(node)[..], [only] if kinds.string_literal == Some(only.kind()));
    COMMENT_KINDS.contains(&node.kind())
        || kind == kinds.comment
        || (kind == kinds.expression_statement && is_bare_string())
}

/// The lines beneath a node that carry a token of code.
fn code_lines(document: &Document, node: Node) -> BTreeSet<usize> {
    let mut lines = BTreeSet::new();
    let mut walker = walk(node);
    while let Some(step) = walker.next() {
        let Step::Enter(current) = step else { continue };
        if is_documentation(document, current) {
            walker.skip_children();
        } else if current.child_count() == 0 {
            lines.extend(
                document.parsed.start_of(current).line..=document.parsed.end_of(current).line,
            );
        }
    }
    lines
}

/// The lines of a callable that carry code, from its anchor to the end of its body.
///
/// decision: blank lines, comments, and documentation strings are not counted. A six-line method
/// under a thirty-line docstring is not a large function, and counting the raw span would
/// penalize documenting code.
fn line_count(document: &Document, callable: &CallableView) -> usize {
    let mut lines = code_lines(document, callable.anchor);
    lines.extend(code_lines(document, callable.body));
    lines.len()
}

/// The finding for a file with more large functions than allowed, at the first of them, naming
/// the longest three.
///
/// decision: this is independent of how many functions the file has — thirty small functions are
/// fine, six sprawling ones are not.
fn large_function_finding(document: &Document, functions: &[&CallableView]) -> Option<Violation> {
    let options = &document.options.coherence;
    let large: Vec<(&CallableView, usize)> = functions
        .iter()
        .map(|callable| (*callable, line_count(document, callable)))
        .filter(|(_, lines)| count(*lines) > options.large_function_lines)
        .collect();
    if count(large.len()) <= options.max_large_functions {
        return None;
    }
    let mut longest = large.clone();
    longest.sort_by_key(|(_, lines)| Reverse(*lines));
    let named: Vec<String> = longest
        .iter()
        .take(MAX_FUNCTIONS_SHOWN)
        .map(|(callable, lines)| format!("{} ({lines})", function_sprawl::display_name(callable)))
        .collect();
    let far_too_many = large.len() as f64
        > options.max_large_functions as f64 * options.large_function_severity_multiplier;
    let message = format!(
        "{} functions exceed {} lines of code; the longest are {}. Large functions carry more complexity than function count alone suggests.",
        large.len(),
        options.large_function_lines,
        named.join(", ")
    );
    let severity = if far_too_many {
        Severity::High
    } else {
        Severity::Medium
    };
    Some(finding(
        document,
        large.first().map(|(callable, _)| callable.anchor),
        severity,
        message,
    ))
}

/// The import findings of a file: those of its production imports, then those of the imports
/// inside inline test code.
///
/// decision: inline test code is a test file written inside a production file, so its imports are
/// judged on their own. `use super::*` there is how a test module reaches the code it tests and
/// is not scope pollution.
/// decision: type-only imports count unless the project switches that off — a reader still has to
/// know every module a file names.
fn import_findings(document: &Document, imports: &[ImportSite]) -> Vec<Violation> {
    let counted = imports
        .iter()
        .filter(|site| document.options.coherence.count_type_only_imports || !site.type_only);
    let (in_tests, production): (Vec<&ImportSite>, Vec<&ImportSite>) = counted
        .partition(|site| (document.language.is_inline_test_code)(site.node, document.parsed));
    let opens_parent = |site: &&ImportSite| {
        site.info.kind == ImportKind::Wildcard && site.info.source == PARENT_MODULE
    };
    let in_tests: Vec<&ImportSite> = in_tests
        .into_iter()
        .filter(|site| !opens_parent(site))
        .collect();
    [production, in_tests]
        .iter()
        .flat_map(|sites| import_coherence::check(document, sites))
        .collect()
}

/// The findings about a production file's functions and classes: function sprawl, large
/// functions, unrelated classes, then a god class.
///
/// decision: inline test code is left out, as a test file is. The per-function detectors still
/// see every test function.
/// decision: the large-function check sees free functions and methods; function sprawl sees free
/// functions only.
fn responsibility_findings(document: &Document, collected: &Collected) -> Vec<Violation> {
    let in_tests = |node| (document.language.is_inline_test_code)(node, document.parsed);
    let functions: Vec<&CallableView> = collected
        .free_functions
        .iter()
        .filter(|callable| !in_tests(callable.anchor))
        .collect();
    let classes: Vec<&ClassInfo> = collected
        .classes
        .iter()
        .filter(|class| !in_tests(class.node))
        .collect();
    let all_functions: Vec<&CallableView> = functions
        .iter()
        .copied()
        .chain(classes.iter().flat_map(|class| class.methods.iter()))
        .collect();
    function_sprawl::check(document, &functions)
        .into_iter()
        .chain(large_function_finding(document, &all_functions))
        .chain(class_relatedness::check(document, &classes))
        .chain(god_class::check(document, &classes))
        .collect()
}

/// Report a file's coherence findings: import findings, then, unless it is a test file, the
/// findings about its functions and classes.
///
/// decision: a test file is judged on its imports only. Many long test functions, a helper class
/// beside a test class, and a test class with many methods are how tests are written.
pub fn coherence(document: &Document) -> Vec<Violation> {
    let collected = collect(document);
    let mut findings = import_findings(document, &collected.imports);
    if !is_test_file(document.file_name) {
        findings.extend(responsibility_findings(document, &collected));
    }
    findings
}
