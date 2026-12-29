//! # Impedance mismatch
//!
//! Reports a function whose callers in one file agree on how they adapt to it: most of them
//! convert the same argument in the same way, pass the same constant, or handle the result in
//! the same way. The agreement is
//! evidence that the function's shape does not fit its callers. Test code is left out.
//!
//! Reading path: `adaptations` and `result_handling` (how one call adapts) → `agreements` (what the calls of one callee
//! agree on) → `impedance_mismatch` (one finding per callee, or per definition where `by_definition` counts them apart).

mod adaptation;
mod callee;
mod definition;

use std::collections::BTreeMap;

use esa_grammars::Node;

use self::adaptation::{Adaptation, Slot, adaptations, result_handling};
use self::callee::{Callee, Imports};
use self::definition::{Definition, called_definition, definitions_by_name};
use super::test_code::TestCode;
use crate::analyze::Document;
use crate::options::ImpedanceMismatchOptions;
use crate::traversal::{Step, walk};
use crate::violation::{Rule, Severity, Violation};

/// The fewest calls that can agree, whatever the configuration asks for: one call agrees with
/// nothing.
const FEWEST_CALLS: usize = 2;
/// How many agreeing calls a message names by line.
const LINES_NAMED: usize = 3;
/// The longest constant a message quotes in full, in characters.
const QUOTED_LENGTH: usize = 40;

/// Which adaptations of a callee's calls say something about the callee.
///
/// decision: a conversion of an argument is always read. A constant argument and a handling
/// of the result are read only for a function the project can shape; see
/// `Callee::is_a_function` and `LanguageAdapter::builtin_functions`.
#[derive(Clone, Copy)]
struct Read {
    constants: bool,
    result: bool,
}

impl Read {
    /// What is read of a callee the project can or cannot give another shape.
    fn of(callee: &Callee, can_be_shaped: bool, document: &Document) -> Self {
        Self {
            constants: can_be_shaped,
            result: can_be_shaped && !(document.language.result_says_nothing)(&callee.name),
        }
    }

    fn reads(self, adaptation: &Adaptation) -> bool {
        match adaptation.slot {
            Slot::Result => self.result,
            Slot::Position(_) | Slot::Label(_) => self.constants || !adaptation.is_constant,
        }
    }
}

/// One call of a callee and the adaptations it makes.
struct Call<'tree> {
    node: Node<'tree>,
    adaptations: Vec<Adaptation>,
    /// The definition the call calls, when the document proves which one it is.
    definition: Option<Node<'tree>>,
}

/// An adaptation most calls of a callee make, with the calls that make it, in source order.
struct Agreement<'calls, 'tree> {
    adaptation: &'calls Adaptation,
    calls: Vec<&'calls Call<'tree>>,
}

/// Report every callee whose calls in the document agree on an adaptation, in source order, at
/// low severity.
///
/// decision: one finding per callee, about the adaptation the most calls agree on; further
/// agreements of the same callee are named in the same message. The finding is about the
/// function, not about each call.
/// decision: the finding is reported at the function's definition when the document defines
/// exactly one function the callee can be, and otherwise at the first agreeing call. A method
/// called on the object it works on, `self.load`, is looked up by its plain name among the
/// functions of the type the call is written in.
/// decision: a callee is known by the name it is called by. Calls on a receiver count as one
/// callee only when the receiver is written the same way, so `item.invoke()` and
/// `job.invoke()` are two callees.
/// decision: the calls of one callee are counted apart by the definition they call only when the
/// document proves the definition of every one of them; see `by_definition`. Calls written
/// differently are never counted together.
/// invariant: a test file yields nothing, and a test scope in a production file adds no calls.
pub fn impedance_mismatch(document: &Document) -> Vec<Violation> {
    let test_code = TestCode::new(false);
    if test_code.exempts_file(document) {
        return Vec::new();
    }
    let definitions = definitions_by_name(document);
    let mut imports = Imports::default();
    let mut calls_by_callee: BTreeMap<Callee, Vec<Call>> = BTreeMap::new();
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if test_code.exempts_scope(document, node) {
            steps.skip_children();
            continue;
        }
        imports.add(node, document);
        if let Some((callee, call)) = named_call(node, &definitions, document) {
            calls_by_callee.entry(callee).or_default().push(call);
        }
    }
    let mut findings: Vec<Violation> = calls_by_callee
        .into_iter()
        .flat_map(|(callee, calls)| {
            callee_findings(&callee, calls, &definitions, &imports, document)
        })
        .collect();
    findings.sort_by_key(|finding| (finding.line, finding.column));
    findings
}

/// The findings about the functions called under one written name: at most one for each
/// definition its calls are counted apart by.
///
/// invariant: calls that may call an imported function are not counted apart; see
/// `Imports::may_replace`.
fn callee_findings<'tree>(
    callee: &Callee,
    calls: Vec<Call<'tree>>,
    definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
    imports: &Imports,
    document: &Document,
) -> Vec<Violation> {
    let defined = callee.definitions(definitions, document);
    let can_be_shaped = callee.is_a_function(imports, document)
        && (!defined.is_empty() || !callee.is_builtin(document));
    let read = Read::of(callee, can_be_shaped, document);
    let only_definition = match defined[..] {
        [only] => Some(only.anchor),
        _ => None,
    };
    let groups = by_definition(calls, |definition| {
        imports.may_replace(callee, definition, document)
    });
    groups
        .into_iter()
        .filter_map(|(definition, calls)| {
            let anchor = definition.or(only_definition);
            finding(callee, &calls, anchor, read, document)
        })
        .collect()
}

/// The calls of one callee, apart by the definition they call, in the order of the definitions.
///
/// decision: all or nothing. When the definition of one call is not proven, or is doubtful, the calls stay
/// together without a definition. Counting only some of them apart would leave the calls of one
/// function in two groups, each too small to agree.
fn by_definition<'tree>(
    calls: Vec<Call<'tree>>,
    is_doubtful: impl Fn(Node) -> bool,
) -> Vec<(Option<Node<'tree>>, Vec<Call<'tree>>)> {
    if calls
        .iter()
        .any(|call| call.definition.is_none_or(&is_doubtful))
    {
        return vec![(None, calls)];
    }
    let mut groups: BTreeMap<Option<usize>, (Option<Node>, Vec<Call>)> = BTreeMap::new();
    for call in calls {
        let position = call.definition.map(|definition| definition.start_byte());
        groups
            .entry(position)
            .or_insert_with(|| (call.definition, Vec::new()))
            .1
            .push(call);
    }
    groups.into_values().collect()
}

/// The finding about a callee, when enough of these calls agree on an adaptation: at `anchor`,
/// or without one at the first agreeing call.
fn finding(
    callee: &Callee,
    calls: &[Call],
    anchor: Option<Node>,
    read: Read,
    document: &Document,
) -> Option<Violation> {
    let agreed = agreements(calls, read, document.options.impedance_mismatch);
    let first = agreed.first()?;
    Some(Violation::new(
        Rule::ImpedanceMismatch,
        Severity::Low,
        document
            .parsed
            .start_of(anchor.unwrap_or(first.calls[0].node)),
        message(&callee.name, calls.len(), &agreed, document),
    ))
}

/// The call a node is, with the adaptations it makes, when it calls a callee that has a name.
fn named_call<'tree>(
    node: Node<'tree>,
    definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
    document: &Document,
) -> Option<(Callee, Call<'tree>)> {
    let site = (document.language.call_site)(node, document.parsed)?;
    let callee = Callee::of(&site, node, document)?;
    let is_defined_here = !callee.definitions(definitions, document).is_empty();
    let mut adaptations = adaptations(&site, is_defined_here, document);
    adaptations.extend(result_handling(node, document).map(|written| Adaptation {
        slot: Slot::Result,
        written,
        is_constant: false,
    }));
    let definition = called_definition(&callee, &site, node, definitions, document);
    let call = Call {
        node,
        adaptations,
        definition,
    };
    Some((callee, call))
}

/// A constant as a message quotes it: on one line, and cut where it is long.
fn shortened(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > QUOTED_LENGTH {
        format!("{}…", line.chars().take(QUOTED_LENGTH).collect::<String>())
    } else {
        line
    }
}

/// The adaptations enough calls of one callee make, the one with the most calls first and
/// otherwise in the order of their arguments.
///
/// invariant: an agreement holds at least `min_calls` calls, and never fewer than two, and at
/// least `min_share` of all calls of the callee. An adaptation that `read` leaves out is no
/// agreement.
fn agreements<'calls, 'tree>(
    calls: &'calls [Call<'tree>],
    read: Read,
    thresholds: ImpedanceMismatchOptions,
) -> Vec<Agreement<'calls, 'tree>> {
    let min_calls = usize::try_from(thresholds.min_calls)
        .unwrap_or(FEWEST_CALLS)
        .max(FEWEST_CALLS);
    let mut by_adaptation: BTreeMap<&Adaptation, Vec<&Call>> = BTreeMap::new();
    for call in calls {
        for adaptation in &call.adaptations {
            if read.reads(adaptation) {
                by_adaptation.entry(adaptation).or_default().push(call);
            }
        }
    }
    let mut agreed: Vec<Agreement> = by_adaptation
        .into_iter()
        .filter(|(_, agreeing)| {
            agreeing.len() >= min_calls
                && agreeing.len() as f64 >= thresholds.min_share * calls.len() as f64
        })
        .map(|(adaptation, calls)| Agreement { adaptation, calls })
        .collect();
    agreed.sort_by_key(|agreement| std::cmp::Reverse(agreement.calls.len()));
    agreed
}

/// An adaptation as a clause of the message, from its verb on: which argument is passed how,
/// or how the result is handled.
fn described(adaptation: &Adaptation) -> String {
    let written = shortened(&adaptation.written);
    match &adaptation.slot {
        Slot::Position(position) => {
            format!("pass argument {} as '{written}'", position + 1)
        }
        Slot::Label(label) => format!("pass '{label}' as '{written}'"),
        Slot::Result => format!("handle the result with '{written}'"),
    }
}

/// The one-based lines of the first agreeing calls, and how many more there are.
fn lines_named(calls: &[&Call], document: &Document) -> String {
    let mut all: Vec<usize> = calls
        .iter()
        .map(|call| document.parsed.start_of(call.node).line + 1)
        .collect();
    all.dedup();
    let lines: Vec<String> = all.iter().take(LINES_NAMED).map(usize::to_string).collect();
    match (all.len(), all.len().saturating_sub(LINES_NAMED)) {
        (1, _) => format!("line {}", lines[0]),
        (_, 0) => format!("lines {}", lines.join(", ")),
        (_, more) => format!("lines {} and {more} more", lines.join(", ")),
    }
}

fn message(callee: &str, total: usize, agreed: &[Agreement], document: &Document) -> String {
    let first = &agreed[0];
    let further: String = agreed[1..]
        .iter()
        .map(|agreement| {
            format!(
                ", and {} {}",
                agreement.calls.len(),
                described(agreement.adaptation)
            )
        })
        .collect();
    format!(
        "Impedance mismatch: {} of {total} calls to '{callee}' in this file {} ({}){further}. When callers agree on how they adapt to a function, its shape does not fit them: move the adaptation into the function, or into one adapter when the function is not yours to change.",
        first.calls.len(),
        described(first.adaptation),
        lines_named(&first.calls, document),
    )
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        cpp_findings, csharp_findings, erlang_findings, fsharp_findings, kotlin_findings,
        python_findings, python_findings_in, rust_findings,
    };
    use crate::options::Options;

    /// The line of each finding and what its message says before the advice.
    fn stated(source: &str) -> Vec<(usize, String)> {
        python_findings(impedance_mismatch, source, &Options::default())
            .into_iter()
            .map(|finding| {
                let claim = finding
                    .message
                    .split(". When callers")
                    .next()
                    .unwrap_or_default();
                (finding.line, claim.to_owned())
            })
            .collect()
    }

    /// `count` calls of `load`, each on a line of its own, that convert the second argument.
    fn converting(count: usize) -> String {
        "load(wheel, canonical(name))\n".repeat(count)
    }

    #[test]
    fn three_calls_that_convert_one_argument_alike_are_one_low_finding_at_the_first_call() {
        let found = python_findings(impedance_mismatch, &converting(3), &Options::default());

        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (0, 0, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Impedance mismatch: 3 of 3 calls to 'load' in this file pass argument 2 as 'canonical(…)' (lines 1, 2, 3). When callers agree on how they adapt to a function, its shape does not fit them: move the adaptation into the function, or into one adapter when the function is not yours to change."
        );
    }

    #[test]
    fn two_agreeing_calls_are_too_few() {
        assert!(stated(&converting(2)).is_empty());
    }

    #[test]
    fn three_of_four_calls_agree_and_three_of_five_do_not() {
        let three_of_four = format!("{}load(wheel, name)\n", converting(3));
        assert_eq!(stated(&three_of_four).len(), 1);

        let three_of_five = format!("{three_of_four}load(wheel, other)\n");
        assert!(stated(&three_of_five).is_empty());
    }

    #[test]
    fn calls_past_the_third_are_counted_and_not_named() {
        assert_eq!(
            stated(&converting(5)),
            [(
                0,
                "Impedance mismatch: 5 of 5 calls to 'load' in this file pass argument 2 as 'canonical(…)' (lines 1, 2, 3 and 2 more)"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_constant_and_a_method_without_arguments_are_adaptations_too() {
        assert_eq!(
            stated("pad(day, 2)\npad(month, 2)\npad(hour, 2)\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'pad' in this file pass argument 2 as '2' (lines 1, 2, 3)"
        );
        assert_eq!(
            stated("show(out, a.strip())\nshow(out, b.strip())\nshow(out, c.d.strip())\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'show' in this file pass argument 2 as '….strip()' (lines 1, 2, 3)"
        );
    }

    #[test]
    fn an_argument_passed_by_name_is_known_by_its_name_at_any_position() {
        assert_eq!(
            stated("run(a, quiet=True)\nrun(b, c, quiet=True)\nrun(quiet=True)\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'run' in this file pass 'quiet' as 'True' (lines 1, 2, 3)"
        );
    }

    #[test]
    fn further_agreements_of_one_callee_are_named_after_the_one_with_the_most_calls() {
        let source = "open_store(a, \"r\", lock=False)\nopen_store(b, \"r\", lock=False)\nopen_store(c, \"r\", lock=False)\nopen_store(d, \"r\")\n";
        assert_eq!(
            stated(source),
            [(
                0,
                "Impedance mismatch: 4 of 4 calls to 'open_store' in this file pass argument 2 as '\"r\"' (lines 1, 2, 3 and 1 more), and 3 pass 'lock' as 'False'"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_sole_argument_counts_only_for_a_function_the_file_defines_and_is_reported_there() {
        let calls = "wrap(encode(a))\nwrap(encode(b))\nwrap(encode(c))\n";
        assert!(stated(calls).is_empty());

        let defined = format!("{calls}def wrap(value):\n    return [value]\n");
        assert_eq!(
            stated(&defined),
            [(
                3,
                "Impedance mismatch: 3 of 3 calls to 'wrap' in this file pass argument 1 as 'encode(…)' (lines 1, 2, 3)"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_name_defined_twice_is_reported_at_the_first_agreeing_call() {
        let source = format!(
            "class A:\n    def load(self, a, b):\n        pass\nclass B:\n    def load(self, a, b):\n        pass\n{}",
            converting(3)
        );
        assert_eq!(stated(&source)[0].0, 6);
    }

    #[test]
    fn calls_on_receivers_written_differently_are_different_callees() {
        assert!(stated("a.put(k, 1)\nb.put(k, 1)\nc.put(k, 1)\n").is_empty());
        assert_eq!(
            stated("self.put(k, 1)\nself.put(j, 1)\nself.put(i, 1)\n").len(),
            1
        );
    }

    #[test]
    fn a_callee_that_is_not_a_path_of_names_is_no_callee() {
        assert!(stated("make()(a, 1)\nmake()(b, 1)\nmake()(c, 1)\n").is_empty());
    }

    #[test]
    fn findings_follow_source_order_and_not_the_order_of_names() {
        let source = "zip_up(a, 1)\nzip_up(b, 1)\nzip_up(c, 1)\nadd(a, 2)\nadd(b, 2)\nadd(c, 2)\n";
        let lines: Vec<usize> = stated(source).into_iter().map(|(line, _)| line).collect();
        assert_eq!(lines, [0, 3]);
    }

    #[test]
    fn a_long_constant_is_cut_in_the_message() {
        let text = "x".repeat(60);
        let source = format!("log(a, \"{text}\")\n").repeat(3);
        let claim = &stated(&source)[0].1;
        assert!(
            claim.contains(&format!("'\"{}…'", "x".repeat(39))),
            "{claim}"
        );
    }

    #[test]
    fn constants_that_differ_past_where_a_message_cuts_them_do_not_agree() {
        let shared = "y".repeat(50);
        let source: String = ["one", "two", "three"]
            .iter()
            .map(|end| format!("log(a, \"{shared} {end}\")\n"))
            .collect();
        assert!(stated(&source).is_empty());
    }

    #[test]
    fn a_method_called_on_its_own_object_is_a_function_the_file_defines() {
        let source = "class Store:\n    def put(self, value):\n        pass\n    def fill(self, a, b, c):\n        self.put(encode(a))\n        self.put(encode(b))\n        self.put(encode(c))\n";
        assert_eq!(
            stated(source),
            [(
                1,
                "Impedance mismatch: 3 of 3 calls to 'self.put' in this file pass argument 1 as 'encode(…)' (lines 5, 6, 7)"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_method_called_on_its_own_object_is_not_a_function_outside_its_type() {
        let calls = "class Client:\n    def run(self, a, b, c):\n        self.send(encode(a))\n        self.send(encode(b))\n        self.send(encode(c))\n";
        let beside_a_function = format!("def send(message):\n    pass\n{calls}");
        assert!(stated(&beside_a_function).is_empty());

        let beside_another_class =
            format!("class Server:\n    def send(self, message):\n        pass\n{calls}");
        assert!(stated(&beside_another_class).is_empty());
    }

    #[test]
    fn the_same_method_name_in_two_types_is_two_callees_each_reported_at_its_definition() {
        let class = |name: &str| {
            format!(
                "class {name}:\n    def put(self, value):\n        pass\n    def fill(self, a, b, c):\n        self.put(encode(a))\n        self.put(encode(b))\n        self.put(encode(c))\n"
            )
        };
        let source = format!("{}{}", class("Store"), class("Cache"));
        let lines: Vec<usize> = stated(&source).into_iter().map(|(line, _)| line).collect();
        assert_eq!(lines, [1, 8]);
    }

    #[test]
    fn a_function_or_a_method_named_like_a_dictated_function_is_still_a_conversion() {
        let own_move = "void f() {\n    add(index, move(a));\n    add(index, move(b));\n    add(index, move(c));\n}\n";
        assert_eq!(
            cpp_findings(impedance_mismatch, own_move, &Options::default()).len(),
            1
        );

        let method = own_move
            .replace("move(a)", "a.move()")
            .replace("move(b)", "b.move()")
            .replace("move(c)", "c.move()");
        assert_eq!(
            cpp_findings(impedance_mismatch, &method, &Options::default()).len(),
            1
        );
    }

    #[test]
    fn overloads_with_different_arity_are_resolved_separately() {
        let source = "def parse(value):\n    return value\ndef parse(value, mode):\n    return value\nparse(canonical(a))\nparse(canonical(b))\nparse(canonical(c))\nparse(a, canonical(b))\nparse(c, canonical(d))\nparse(e, canonical(f))\n";
        let found = stated(source);

        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].0, 0);
        assert_eq!(found[1].0, 2);
        assert!(found[0].1.contains("argument 1 as 'canonical(…)'"));
        assert!(found[1].1.contains("argument 2 as 'canonical(…)'"));
    }

    #[test]
    fn same_signature_overloads_remain_a_syntactic_fallback() {
        let source = "def parse(value):\n    return value\ndef parse(value):\n    return value\nparse(canonical(a))\nparse(canonical(b))\nparse(canonical(c))\n";
        let found = stated(source);

        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, 4);
        assert!(found[0].1.contains("3 of 3 calls to 'parse'"));
    }

    #[test]
    fn methods_with_different_arity_are_resolved_within_their_type() {
        let source = "class Store:\n    def put(self, value):\n        pass\n    def put(self, value, mode):\n        pass\n    def fill(self, a, b, c):\n        self.put(encode(a))\n        self.put(encode(b))\n        self.put(encode(c))\n        self.put(a, encode(b))\n        self.put(c, encode(d))\n        self.put(e, encode(f))\n";
        let found = stated(source);

        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].0, 1);
        assert_eq!(found[1].0, 3, "{found:?}");
        assert!(found[0].1.contains("argument 1 as 'encode(…)'"));
        assert!(found[1].1.contains("argument 2 as 'encode(…)'"));
    }

    #[test]
    fn rust_methods_with_different_arity_do_not_count_the_receiver() {
        let source = "struct Store;\nimpl Store {\n    fn put(&mut self, value: &str) {}\n    fn put(&mut self, value: &str, mode: &str) {}\n    fn fill(&mut self) {\n        self.put(canonical(a));\n        self.put(canonical(b));\n        self.put(canonical(c));\n        self.put(a, canonical(b));\n        self.put(c, canonical(d));\n        self.put(e, canonical(f));\n    }\n}\n";
        let found = rust_findings(impedance_mismatch, source, &Options::default());

        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(
            found.iter().map(|finding| finding.line).collect::<Vec<_>>(),
            [2, 3]
        );
        assert!(found[0].message.contains("argument 1 as 'canonical(…)'"));
        assert!(found[1].message.contains("argument 2 as 'canonical(…)'"));
    }

    #[test]
    fn same_named_functions_in_different_modules_are_resolved_separately() {
        let source = "mod first {\n    fn parse(value: &str) -> &str { value }\n    fn call() {\n        parse(canonical(a));\n        parse(canonical(b));\n        parse(canonical(c));\n    }\n}\nmod second {\n    fn parse(value: &str) -> &str { value }\n    fn call() {\n        parse(canonical(a));\n        parse(canonical(b));\n        parse(canonical(c));\n    }\n}\n";
        let found = rust_findings(impedance_mismatch, source, &Options::default());

        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(
            found.iter().map(|finding| finding.line).collect::<Vec<_>>(),
            [1, 9]
        );
        assert!(
            found
                .iter()
                .all(|finding| finding.message.contains("3 of 3 calls"))
        );
    }

    /// What each finding says before the lines it names, with its line.
    fn claims(found: Vec<crate::detectors::test_support::Reported>) -> Vec<(usize, String)> {
        found
            .into_iter()
            .map(|finding| {
                let claim = finding.message.split(" (line").next().unwrap_or_default();
                let claim = claim.trim_start_matches("Impedance mismatch: ");
                (finding.line, claim.replace(" in this file", ""))
            })
            .collect()
    }

    #[test]
    fn a_plain_call_is_not_counted_with_a_method_of_the_same_name() {
        let source = "class Store:\n    def len(self, value):\n        pass\n    def fill(self, a, b, c):\n        self.len(encode(a))\n        self.len(encode(b))\n        self.len(encode(c))\n        len(encode(a))\n        len(encode(b))\n        len(encode(c))\n";
        let found = stated(source);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].1.contains("3 of 3 calls to 'len'"), "{found:?}");
        assert!(
            found[1].1.contains("3 of 3 calls to 'self.len'"),
            "{found:?}"
        );

        let imported = "from lib import send\nclass C:\n    def send(self, v):\n        pass\n    def f(self, a, b, c):\n        self.send(encode(a))\n        self.send(encode(b))\n        send(encode(c))\n";
        assert!(stated(imported).is_empty());
    }

    #[test]
    fn a_definition_that_takes_varying_arguments_keeps_all_calls_together() {
        let calls =
            "parse(encode(a))\nparse(encode(b))\nparse(encode(c), m)\nparse(encode(d), m)\n";
        let overloaded = format!(
            "@overload\ndef parse(v): ...\n@overload\ndef parse(v, mode): ...\ndef parse(v, mode=None):\n    return v\n{calls}"
        );
        let found = stated(&overloaded);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("4 of 4 calls to 'parse'"), "{found:?}");

        for other in ["v, *rest", "v, *rest: int", "v, **options"] {
            let source = format!("def parse(v):\n    pass\ndef parse({other}):\n    pass\n{calls}");
            assert_eq!(stated(&source).len(), 1, "{other}");
        }
    }

    #[test]
    fn a_cpp_default_or_variadic_overload_is_not_ruled_out() {
        let calls =
            "void f() {\n    parse(encode(a));\n    parse(encode(b));\n    parse(encode(c));\n}\n";
        let of = |source: &str| {
            claims(cpp_findings(
                impedance_mismatch,
                source,
                &Options::default(),
            ))
        };
        for other in [
            "const char* v, const char* m = \"x\"",
            "const char* v, ...",
            "T... v",
        ] {
            let source = format!("void parse(int v) {{}}\nvoid parse({other}) {{}}\n{calls}");
            assert_eq!(
                of(&source),
                [(
                    3,
                    "3 of 3 calls to 'parse' pass argument 1 as 'encode(…)'".to_owned()
                )],
                "{other}"
            );
        }
        let fixed = format!("void parse(int v) {{}}\nvoid parse(int v, int m) {{}}\n{calls}");
        assert_eq!(of(&fixed)[0].0, 0);
    }

    #[test]
    fn a_call_that_spreads_its_arguments_keeps_all_calls_together() {
        let source = "def parse(v):\n    pass\ndef parse(v, mode):\n    pass\nparse(encode(a))\nparse(encode(b))\nparse(encode(c))\nparse(*rest)\n";
        let found = stated(source);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("3 of 4 calls"), "{found:?}");
    }

    #[test]
    fn a_rust_method_called_on_its_type_is_not_counted_with_one_called_on_its_object() {
        let source = "impl Store {\n    fn put(&mut self, v: &str) {}\n    fn fill(&mut self) {\n        self.put(encode(a));\n        self.put(encode(b));\n        self.put(encode(c));\n        Self::put(self, encode(a));\n        Self::put(self, encode(b));\n        Self::put(self, encode(c));\n    }\n}\n";
        let found = claims(rust_findings(
            impedance_mismatch,
            source,
            &Options::default(),
        ));
        assert_eq!(
            found,
            [
                (
                    1,
                    "3 of 3 calls to 'Self::put' pass argument 2 as 'encode(…)'".to_owned()
                ),
                (
                    1,
                    "3 of 3 calls to 'self.put' pass argument 1 as 'encode(…)'".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_function_imported_into_another_module_keeps_all_its_calls_together() {
        let source = "fn parse(v: &str) {}\nfn f() {\n    parse(encode(a));\n    parse(encode(b));\n}\nmod first {\n    use super::parse;\n    fn f() {\n        parse(encode(a));\n        parse(encode(b));\n    }\n}\nmod second {\n    fn parse(v: &str) {}\n}\n";
        let found = claims(rust_findings(
            impedance_mismatch,
            source,
            &Options::default(),
        ));
        assert_eq!(
            found,
            [(
                2,
                "4 of 4 calls to 'parse' pass argument 1 as 'encode(…)'".to_owned()
            )]
        );
    }

    #[test]
    fn overloads_called_by_their_plain_name_inside_their_type_are_counted_apart() {
        let calls = "Put(Encode(a)); Put(Encode(b)); Put(Encode(c));\nPut(a, Encode(b)); Put(b, Encode(c)); Put(c, Encode(d));";
        let expected = [
            (
                1,
                "3 of 3 calls to 'Put' pass argument 1 as 'Encode(…)'".to_owned(),
            ),
            (
                2,
                "3 of 3 calls to 'Put' pass argument 2 as 'Encode(…)'".to_owned(),
            ),
        ];
        let options = Options::default();

        let csharp = format!(
            "class S {{\nvoid Put(string v) {{}}\nvoid Put(string v, string m) {{}}\nvoid Fill() {{\n{calls}\n}}\n}}\n"
        );
        assert_eq!(
            claims(csharp_findings(impedance_mismatch, &csharp, &options)),
            expected
        );
        assert_eq!(
            claims(cpp_findings(
                impedance_mismatch,
                &csharp.replace("}\n}\n", "}\n};\n"),
                &options
            )),
            expected
        );
        // A Kotlin function whose name starts uppercase would be a constructor.
        let kotlin = csharp
            .replace("void Put(string v)", "fun put(v: String)")
            .replace(
                "void Put(string v, string m)",
                "fun put(v: String, m: String)",
            )
            .replace("void Fill", "fun fill")
            .replace("Put(", "put(")
            .replace("Encode(", "encode(");
        let expected = expected.map(|(line, claim)| {
            let claim = claim.replace("Put", "put").replace("Encode", "encode");
            (line, claim)
        });
        assert_eq!(
            claims(kotlin_findings(impedance_mismatch, &kotlin, &options)),
            expected
        );
        // A lambda after the list is an argument the list does not hold.
        let with_a_lambda = kotlin.replace("put(encode(a));", "put(encode(a)) { it };");
        let found = kotlin_findings(impedance_mismatch, &with_a_lambda, &options);
        assert!(found.is_empty(), "{}", found.len());
    }

    #[test]
    fn a_csharp_params_overload_is_not_ruled_out() {
        let source = "class S {\nvoid Put(string v) {}\nvoid Put(params string[] v) {}\nvoid Fill() {\nPut(Encode(a));\nPut(Encode(b));\nPut(Encode(c));\n}\n}\n";
        let found = claims(csharp_findings(
            impedance_mismatch,
            source,
            &Options::default(),
        ));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, 4, "{found:?}");
    }

    #[test]
    fn a_fsharp_function_that_takes_a_tuple_is_counted_apart_in_each_module() {
        let module = |name: &str| {
            format!(
                "module {name} =\n    let pair (a: string, b: string) = a\n    let p = pair (x, encode x)\n    let q = pair (y, encode y)\n    let r = pair (z, encode z)\n"
            )
        };
        let source = format!("{}{}", module("C"), module("D"));
        let found = claims(fsharp_findings(
            impedance_mismatch,
            &source,
            &Options::default(),
        ));
        let claim = "3 of 3 calls to 'pair' pass argument 2 as 'encode(…)'".to_owned();
        assert_eq!(found, [(1, claim.clone()), (6, claim)]);
    }

    #[test]
    fn a_nested_function_is_not_what_calls_outside_its_function_call() {
        let nested = "def f():\n    def print(v):\n        pass\ndef g():\n    def print(v, m):\n        pass\n";
        let calls = "print(encode(a))\nprint(encode(b))\nprint(encode(c))\nprint(a, encode(b))\nprint(b, encode(c))\nprint(c, encode(d))\n";
        assert!(stated(&format!("{nested}{calls}")).is_empty());

        let csharp = "using static System.Console;\nclass C {\nvoid F() { void Write(string v) {} }\nvoid G() { void Write(string v, string m) {} }\nvoid H() {\nWrite(Encode(a)); Write(Encode(b)); Write(Encode(c));\nWrite(a, Encode(b)); Write(b, Encode(c)); Write(c, Encode(d));\n}\n}\n";
        let found = csharp_findings(impedance_mismatch, csharp, &Options::default());
        assert!(found.is_empty());

        let method = "class C:\n    def f(self):\n        def put(self, v):\n            pass\n    def put(self, v, m):\n        pass\n    def g(self, a, b, c):\n        self.put(encode(a))\n        self.put(encode(b))\n        self.put(encode(c))\n";
        assert_eq!(stated(method)[0].0, 7, "at the first call");
    }

    #[test]
    fn a_nested_function_is_what_calls_inside_its_function_call() {
        let function = |name: &str| {
            format!(
                "def {name}(a, b, c):\n    def show(v):\n        pass\n    show(encode(a))\n    show(encode(b))\n    show(encode(c))\n"
            )
        };
        let source = format!("{}{}", function("f"), function("g"));
        let lines: Vec<usize> = stated(&source).into_iter().map(|(line, _)| line).collect();
        assert_eq!(lines, [1, 7]);

        let csharp = "class C {\nvoid F() {\nvoid Show(string v) {}\nShow(Encode(a)); Show(Encode(b)); Show(Encode(c));\n}\nvoid G() {\nvoid Show(string v) {}\nShow(Encode(a)); Show(Encode(b)); Show(Encode(c));\n}\n}\n";
        let found = csharp_findings(impedance_mismatch, csharp, &Options::default());
        let lines: Vec<usize> = found.iter().map(|finding| finding.line).collect();
        assert_eq!(lines, [2, 6]);
    }

    #[test]
    fn an_import_of_every_name_replaces_only_the_definitions_before_it() {
        let definitions = "def parse(v):\n    pass\ndef parse(v, m):\n    pass\n";
        let calls = "parse(encode(a))\nparse(encode(b))\nparse(encode(c))\nparse(a, encode(b))\nparse(b, encode(c))\nparse(c, encode(d))\n";
        let import = "from other import *\n";
        assert!(stated(&format!("{definitions}{import}{calls}")).is_empty());
        assert_eq!(stated(&format!("{import}{definitions}{calls}")).len(), 2);

        let module = "    let pair a b = a\n    let p = pair x (encode x)\n    let q = pair y (encode y)\n    let r = pair z (encode z)\n";
        let before = format!("    open Other\n{module}");
        let after = module.replace("    let p", "    open Other\n    let p");
        let of = |opening: &str| {
            let source = format!("module C =\n{opening}module D =\n{module}");
            claims(fsharp_findings(
                impedance_mismatch,
                &source,
                &Options::default(),
            ))
        };
        assert_eq!(of(&before).len(), 2);
        let found = of(&after);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("6 of 6"), "{found:?}");
    }

    #[test]
    fn erlang_functions_of_one_name_and_different_arity_are_different_callees() {
        let source = "-module(m).\nwrap(T) -> wrap(T, 0).\nwrap(T, N) -> {T, N}.\nf(A, B, C) -> [wrap(trim(A)), wrap(trim(B)), wrap(trim(C))].\n";
        let found = erlang_findings(impedance_mismatch, source, &Options::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 1);
        assert!(
            found[0]
                .message
                .contains("3 of 3 calls to 'wrap/1' in this file pass argument 1 as 'trim(…)'"),
            "{}",
            found[0].message
        );
    }

    #[test]
    fn an_erlang_call_in_another_module_is_one_call_and_can_be_a_conversion() {
        let source = "-module(m).\nf(W, A, B, C) ->\n    store:load(W, string:trim(A)),\n    store:load(W, string:trim(B)),\n    store:load(W, string:trim(C)).\n";
        let found = erlang_findings(impedance_mismatch, source, &Options::default());
        assert_eq!(found.len(), 1);
        assert!(
            found[0].message.contains(
                "3 of 3 calls to 'store:load/2' in this file pass argument 2 as 'string:trim(…)'"
            ),
            "{}",
            found[0].message
        );
    }

    #[test]
    fn a_function_the_language_dictates_is_no_adaptation() {
        let moved = "void f() {\n    add(index, std::move(a));\n    add(index, std::move(b));\n    add(index, std::move(c));\n}\n";
        assert!(cpp_findings(impedance_mismatch, moved, &Options::default()).is_empty());

        let shared = "fn f() {\n    add(index, Arc::clone(&a));\n    add(index, Arc::clone(&b));\n    add(index, Arc::clone(&c));\n}\n";
        assert!(rust_findings(impedance_mismatch, shared, &Options::default()).is_empty());

        let viewed = shared
            .replace("Arc::clone(&a)", "a.as_str()")
            .replace("Arc::clone(&b)", "b.as_str()")
            .replace("Arc::clone(&c)", "c.as_str()");
        assert!(rust_findings(impedance_mismatch, &viewed, &Options::default()).is_empty());
    }

    #[test]
    fn a_method_invoked_on_the_result_is_an_adaptation_with_or_without_arguments() {
        assert_eq!(
            stated("a = find(x).strip()\nb = find(y).strip()\nc = find(z).strip()\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'find' in this file handle the result with '.strip()' (lines 1, 2, 3)"
        );
        assert_eq!(
            stated("a = find(x).get(k)\nb = find(y).get(k)\nc = (find(z)\n    .get(k))\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'find' in this file handle the result with '.get(k)' (lines 1, 2, 3)"
        );
        assert!(stated("a = find(x).get(k)\nb = find(y).get(j)\nc = find(z).get(i)\n").is_empty());
    }

    #[test]
    fn a_constant_index_into_the_result_is_an_adaptation_and_a_varying_one_is_not() {
        assert_eq!(
            stated("a = guess(x)[0]\nb = guess(y)[0]\nc = guess(z)[0]\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'guess' in this file handle the result with '[0]' (lines 1, 2, 3)"
        );
        assert!(stated("a = guess(x)[i]\nb = guess(y)[i]\nc = guess(z)[i]\n").is_empty());
    }

    #[test]
    fn a_result_that_is_used_in_different_ways_or_only_named_is_no_adaptation() {
        assert!(stated("a = find(x).strip()\nb = find(y).lower()\nc = find(z)\n").is_empty());
        assert!(stated("a = find(x).name\nb = find(y).name\nc = find(z).name\n").is_empty());
        assert!(stated("a = not find(x)\nb = not find(y)\nc = not find(z)\n").is_empty());
    }

    #[test]
    fn the_result_of_a_method_on_a_value_is_not_read_and_that_of_a_module_member_is() {
        let on_a_value = "a = counts.entry(x).first()\nb = counts.entry(y).first()\nc = counts.entry(z).first()\n";
        assert!(stated(on_a_value).is_empty());

        let imported = format!("import counts\n{on_a_value}");
        assert_eq!(stated(&imported).len(), 1);

        let on_a_type = on_a_value.replace("counts.", "Counts.");
        assert_eq!(stated(&on_a_type).len(), 1);

        let on_its_own_object = on_a_value.replace("counts.", "self.");
        assert_eq!(stated(&on_its_own_object).len(), 1);

        let on_a_field_of_its_own_object = on_a_value.replace("counts.", "self.counts.");
        assert!(stated(&on_a_field_of_its_own_object).is_empty());
    }

    #[test]
    fn an_argument_and_the_result_of_one_callee_are_named_in_one_message() {
        assert_eq!(
            stated("a = load(w, 0).unwrap()\nb = load(v, 0).unwrap()\nc = load(u, 0).unwrap()\n")
                [0]
            .1,
            "Impedance mismatch: 3 of 3 calls to 'load' in this file pass argument 2 as '0' (lines 1, 2, 3), and 3 handle the result with '.unwrap()'"
        );
    }

    #[test]
    fn a_question_mark_an_await_and_parentheses_are_looked_through() {
        let source = "fn f() {\n    let a = parse(x)?.len();\n    let b = (parse(y)).len();\n    let c = parse(z).await?.len();\n}\n";
        let found = rust_findings(impedance_mismatch, source, &Options::default());
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .contains("3 of 3 calls to 'parse' in this file handle the result with '.len()'")
        );
    }

    #[test]
    fn a_dictated_method_on_the_result_is_no_handling_and_a_conversion_of_the_error_is() {
        let cloned = "fn f() {\n    let a = load(x).clone();\n    let b = load(y).clone();\n    let c = load(z).clone();\n}\n";
        assert!(rust_findings(impedance_mismatch, cloned, &Options::default()).is_empty());

        let converted = "fn f() {\n    let a = scan::files(x).map_err(Failure::Analysis)?;\n    let b = scan::files(y).map_err(Failure::Analysis)?;\n    let c = scan::files(z).map_err(Failure::Analysis)?;\n}\n";
        let found = rust_findings(impedance_mismatch, converted, &Options::default());
        assert!(
            found[0].message.contains(
                "calls to 'scan::files' in this file handle the result with '.map_err(Failure::Analysis)'"
            )
        );
    }

    #[test]
    fn a_result_piped_into_a_function_or_given_a_method_is_handled_in_fsharp() {
        let piped = "module M\n\nlet f a b c =\n    [ find a |> Option.defaultValue 0\n      find b |> Option.defaultValue 0\n      find c |> Option.defaultValue 0\n      find c |> Fable.IdentExpr ]\n";
        let found = fsharp_findings(impedance_mismatch, piped, &Options::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains(
            "3 of 4 calls to 'find' in this file handle the result with '|> Option.defaultValue 0'"
        ));

        let method = "module M\n\nlet f a b c =\n    [ (find a).Trim()\n      (find b).Trim()\n      (find c).Trim() ]\n";
        let found = fsharp_findings(impedance_mismatch, method, &Options::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .message
                .contains("handle the result with '.Trim()'")
        );
    }

    #[test]
    fn the_result_of_a_constructor_or_of_a_chained_collection_function_is_not_read() {
        let built = "fn f() {\n    let a = Builder::new(x).configure(c);\n    let b = Builder::new(y).configure(c);\n    let c = Builder::new(z).configure(c);\n}\n";
        assert!(rust_findings(impedance_mismatch, built, &Options::default()).is_empty());

        let parent = "class A:\n    def a(self):\n        super().a()\n    def b(self):\n        super().a()\n    def c(self):\n        super().a()\n";
        assert!(stated(parent).is_empty());

        let chained = "module M\n\nlet f a b c =\n    [ List.map g a |> String.concat\n      List.map g b |> String.concat\n      List.map g c |> String.concat ]\n";
        assert!(fsharp_findings(impedance_mismatch, chained, &Options::default()).is_empty());
    }

    #[test]
    fn a_rust_member_access_is_on_a_value_even_when_the_name_is_imported() {
        let source = "use core::slice;\nfn f() {\n    let a = slice.first(x).unwrap();\n    let b = slice.first(y).unwrap();\n    let c = slice.first(z).unwrap();\n}\n";
        assert!(rust_findings(impedance_mismatch, source, &Options::default()).is_empty());
    }

    #[test]
    fn calls_on_one_line_name_the_line_once() {
        assert_eq!(
            stated("a = [guess(x)[0], guess(y)[0], guess(z)[0]]\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'guess' in this file handle the result with '[0]' (line 1)"
        );
    }

    #[test]
    fn a_method_on_a_value_is_not_read_in_a_language_whose_imports_are_statements() {
        let source = "function f(counts: Counts, a: Key, b: Key, c: Key) {\n    const x = counts.get(a).total();\n    const y = counts.get(b).total();\n    const z = counts.get(c).total();\n}\n";
        assert!(
            crate::detectors::test_support::typescript_findings(
                impedance_mismatch,
                source,
                &Options::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn the_fewest_calls_and_the_least_share_come_from_the_options() {
        let with = |min_calls: i64, min_share: f64, source: &str| {
            let options = Options {
                impedance_mismatch: ImpedanceMismatchOptions {
                    min_calls,
                    min_share,
                },
                ..Options::default()
            };
            python_findings(impedance_mismatch, source, &options).len()
        };
        let three_of_five = format!("{}load(wheel, a)\nload(wheel, b)\n", converting(3));
        assert_eq!(with(3, 0.75, &three_of_five), 0);
        assert_eq!(with(3, 0.6, &three_of_five), 1);
        assert_eq!(with(4, 0.6, &three_of_five), 0);

        // One call agrees with nothing, whatever is asked for.
        assert_eq!(with(2, 1.0, &converting(2)), 1);
        assert_eq!(with(0, 0.0, &converting(1)), 0);
    }

    #[test]
    fn a_constant_passed_to_a_method_on_a_value_is_not_read_and_a_conversion_is() {
        let constant = "a = meta.get(x, \"\")\nb = meta.get(y, \"\")\nc = meta.get(z, \"\")\n";
        assert!(stated(constant).is_empty());

        let of_a_module = format!("import meta\n{constant}");
        assert_eq!(stated(&of_a_module).len(), 1);

        let on_its_own_object = constant.replace("meta.", "self.");
        assert_eq!(stated(&on_its_own_object).len(), 1);

        let conversion =
            "pre.find(i.haystack(), a)\npre.find(j.haystack(), b)\npre.find(k.haystack(), c)\n";
        assert_eq!(stated(conversion).len(), 1);
    }

    #[test]
    fn a_builtin_is_read_for_conversions_only_unless_the_file_defines_it() {
        let constant =
            "a = getattr(x, k, None)\nb = getattr(y, j, None)\nc = getattr(z, i, None)\n";
        assert!(stated(constant).is_empty());

        let result = "a = open(x, m).read()\nb = open(y, n).read()\nc = open(z, o).read()\n";
        assert!(stated(result).is_empty());

        let conversion = "print(a, encode(x))\nprint(b, encode(y))\nprint(c, encode(z))\n";
        assert_eq!(stated(conversion).len(), 1);

        let defined = format!("def getattr(o, k, d):\n    pass\n{constant}");
        assert_eq!(stated(&defined).len(), 1);
    }

    #[test]
    fn an_erlang_builtin_is_known_without_its_number_of_arguments() {
        let source =
            "-module(m).\nf(A, B, C) ->\n    [element(1, A), element(1, B), element(1, C)].\n";
        assert!(erlang_findings(impedance_mismatch, source, &Options::default()).is_empty());

        let own = "-module(m).\nf(A, B, C) ->\n    [field(1, A), field(1, B), field(1, C)].\n";
        assert_eq!(
            erlang_findings(impedance_mismatch, own, &Options::default()).len(),
            1
        );
    }

    #[test]
    fn a_test_file_and_a_test_scope_yield_nothing() {
        let in_test_file = python_findings_in(
            "test_load.py",
            impedance_mismatch,
            &converting(3),
            &Options::default(),
        );
        assert!(in_test_file.is_empty());

        let in_test_module = "#[cfg(test)]\nmod tests {\n    fn t() {\n        load(w, canonical(a));\n        load(w, canonical(b));\n        load(w, canonical(c));\n    }\n}\n";
        assert!(rust_findings(impedance_mismatch, in_test_module, &Options::default()).is_empty());
    }

    #[test]
    fn a_conversion_the_language_dictates_is_no_adaptation() {
        let cloned = "fn f() {\n    add(index, a.clone());\n    add(index, b.clone());\n    add(index, c.clone());\n}\n";
        assert!(rust_findings(impedance_mismatch, cloned, &Options::default()).is_empty());

        let owned = cloned.replace("clone", "to_owned");
        assert!(rust_findings(impedance_mismatch, &owned, &Options::default()).is_empty());

        let converted = cloned.replace("clone", "to_string");
        assert_eq!(
            rust_findings(impedance_mismatch, &converted, &Options::default()).len(),
            1
        );
    }

    #[test]
    fn a_constructor_that_gives_a_value_its_type_is_no_adaptation() {
        let wrapped = "module M\n\nlet f a b c =\n    join dir (Path a)\n    join dir (Path b)\n    join dir (Path c)\n";
        assert!(fsharp_findings(impedance_mismatch, wrapped, &Options::default()).is_empty());

        let converted = wrapped.replace("Path ", "Path.GetFileName ");
        assert_eq!(
            fsharp_findings(impedance_mismatch, &converted, &Options::default()).len(),
            1
        );

        let variant = "fn f() {\n    push(queue, Job::Expand(a));\n    push(queue, Job::Expand(b));\n    push(queue, Job::Expand(c));\n}\n";
        assert!(rust_findings(impedance_mismatch, variant, &Options::default()).is_empty());
    }

    #[test]
    fn a_piped_value_is_the_last_argument_of_the_call_it_is_piped_into() {
        let piped = "module M\n\nlet f a b c =\n    a |> canonical |> load w\n    b |> canonical |> load w\n    load w (canonical c)\n";
        let found = fsharp_findings(impedance_mismatch, piped, &Options::default());
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .contains("3 of 3 calls to 'load' in this file pass argument 2 as 'canonical(…)'")
        );
    }

    #[test]
    fn a_curried_call_and_a_tuple_of_arguments_are_read_alike() {
        let curried = "module M\n\nlet f a b c =\n    load w (canonical a)\n    load w (canonical b)\n    load w (canonical c)\n";
        let tupled = curried.replace("load w (canonical ", "Loader.Load(w, canonical ");
        for source in [curried, &tupled] {
            let found = fsharp_findings(impedance_mismatch, source, &Options::default());
            assert_eq!(found.len(), 1, "{source}");
            assert!(found[0].message.contains("argument 2 as 'canonical(…)'"));
        }
    }

    #[test]
    fn a_named_argument_is_known_by_its_name() {
        let source = "fun f() {\n    openStore(a, create = false)\n    openStore(b, create = false)\n    openStore(c, create = false)\n}\n";
        let found = kotlin_findings(impedance_mismatch, source, &Options::default());
        assert!(found[0].message.contains("pass 'create' as 'false'"));
    }
}
