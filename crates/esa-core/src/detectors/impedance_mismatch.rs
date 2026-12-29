//! # Impedance mismatch
//!
//! Reports a function the document defines whose callers in the document agree on how they
//! adapt to it: most of them convert the same argument in the same way, pass the same constant,
//! or handle the result in the same way. The agreement is evidence that the function's shape
//! does not fit its callers. Test code is left out.
//!
//! Reading path: `adaptations` and `result_handling` (how one call adapts) → `called_definition`
//! (the function a call calls) → `agreements` (what the calls of one function agree on) →
//! `impedance_mismatch` (one finding per function).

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

/// One call of a callee and the adaptations it makes.
struct Call<'tree> {
    node: Node<'tree>,
    adaptations: Vec<Adaptation>,
    /// The definition the call calls, when the document proves which one it is.
    definition: Option<Node<'tree>>,
}

/// An adaptation most calls of a function make, with the calls that make it, in source order.
struct Agreement<'calls, 'tree> {
    adaptation: &'calls Adaptation,
    calls: Vec<&'calls Call<'tree>>,
}

/// Report every function of the document whose calls in the document agree on an adaptation,
/// in source order, at low severity.
///
/// decision: only a function the document defines is reported, at its definition, and only
/// when the document proves that definition for every call of its name; see `by_definition`.
/// The function is then the project's own, its shape can be changed where the finding is, and
/// nothing has to be guessed about whose function a name is. The cost is that a function whose
/// callers are in other files is not reported.
/// decision: one finding per function, about the adaptation the most calls agree on; further
/// agreements of the same function are named in the same message. The finding is about the
/// function, not about each call.
/// decision: a callee is known by the name it is called by, and a method called on the object
/// it works on, `self.load`, is looked up by its plain name among the functions of the type the
/// call is written in. Calls written differently are never counted together.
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
        .flat_map(|(callee, calls)| callee_findings(&callee, calls, &imports, document))
        .collect();
    findings.sort_by_key(|finding| (finding.line, finding.column));
    findings
}

/// The findings about the functions called under one written name: at most one for each
/// definition its calls call.
///
/// decision: what callers do with the result of a constructor says nothing about it; see
/// `LanguageAdapter::result_says_nothing`.
/// invariant: calls that may call an imported function are not reported; see
/// `Imports::may_replace`.
fn callee_findings(
    callee: &Callee,
    calls: Vec<Call>,
    imports: &Imports,
    document: &Document,
) -> Vec<Violation> {
    let reads_result = !(document.language.result_says_nothing)(&callee.name);
    let is_doubtful = |definition: Node| imports.may_replace(callee, definition, document);
    by_definition(calls, is_doubtful)
        .into_iter()
        .filter_map(|(definition, calls)| {
            let agreed = agreements(&calls, reads_result, document.options.impedance_mismatch);
            let message = message(&callee.name, calls.len(), &agreed, document)?;
            let start = document.parsed.start_of(definition);
            Some(Violation::new(
                Rule::ImpedanceMismatch,
                Severity::Low,
                start,
                message,
            ))
        })
        .collect()
}

/// The calls of one callee by the definition they call, in the order of the definitions.
///
/// decision: all or nothing. When the definition of one call is not proven, or is doubtful,
/// none of the calls is counted. Counting only the proven ones would state a share of the
/// calls of a function that leaves some of its calls out.
fn by_definition<'tree>(
    calls: Vec<Call<'tree>>,
    is_doubtful: impl Fn(Node) -> bool,
) -> Vec<(Node<'tree>, Vec<Call<'tree>>)> {
    let mut groups: BTreeMap<usize, (Node, Vec<Call>)> = BTreeMap::new();
    for call in calls {
        let Some(definition) = call.definition.filter(|found| !is_doubtful(*found)) else {
            return Vec::new();
        };
        let group = groups
            .entry(definition.start_byte())
            .or_insert_with(|| (definition, Vec::new()));
        group.1.push(call);
    }
    groups.into_values().collect()
}

/// The call a node is, with the adaptations it makes, when it calls by name a function the
/// document may define.
fn named_call<'tree>(
    node: Node<'tree>,
    definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
    document: &Document,
) -> Option<(Callee, Call<'tree>)> {
    let site = (document.language.call_site)(node, document.parsed)?;
    let callee = Callee::of(&site, node, document)?;
    if callee.definitions(definitions, document).is_empty() {
        return None;
    }
    let mut adaptations = adaptations(&site, document);
    adaptations.extend(result_handling(node, document).map(|written| Adaptation {
        slot: Slot::Result,
        written,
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
/// least `min_share` of all calls of the function. A handling of the result is an agreement
/// only where `reads_result` says so.
fn agreements<'calls, 'tree>(
    calls: &'calls [Call<'tree>],
    reads_result: bool,
    thresholds: ImpedanceMismatchOptions,
) -> Vec<Agreement<'calls, 'tree>> {
    let min_calls = usize::try_from(thresholds.min_calls)
        .unwrap_or(FEWEST_CALLS)
        .max(FEWEST_CALLS);
    let mut by_adaptation: BTreeMap<&Adaptation, Vec<&Call>> = BTreeMap::new();
    for call in calls {
        for adaptation in &call.adaptations {
            if reads_result || adaptation.slot != Slot::Result {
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

/// What a finding says about a function; `None` when its calls agree on nothing.
fn message(
    callee: &str,
    total: usize,
    agreed: &[Agreement],
    document: &Document,
) -> Option<String> {
    let first = agreed.first()?;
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
    Some(format!(
        "Impedance mismatch: {} of {total} calls to '{callee}' in this file {} ({}){further}. When callers agree on how they adapt to a function, its shape does not fit them: move the adaptation into the function.",
        first.calls.len(),
        described(first.adaptation),
        lines_named(&first.calls, document),
    ))
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        Reported, cpp_findings, csharp_findings, erlang_findings, fsharp_findings, kotlin_findings,
        python_findings, python_findings_in, rust_findings, typescript_findings,
    };
    use crate::options::Options;

    /// A Python function `load` of two parameters, as the last lines of a file.
    const LOAD: &str = "def load(wheel, name):\n    pass\n";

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

    /// What each finding says before the lines it names, with its line.
    fn claims(found: Vec<Reported>) -> Vec<(usize, String)> {
        found
            .into_iter()
            .map(|finding| {
                let claim = finding.message.split(" (line").next().unwrap_or_default();
                let claim = claim.trim_start_matches("Impedance mismatch: ");
                (finding.line, claim.replace(" in this file", ""))
            })
            .collect()
    }

    /// `count` calls of `load`, each on a line of its own, that convert the second argument.
    fn converting(count: usize) -> String {
        "load(wheel, canonical(name))\n".repeat(count)
    }

    /// A Python function with this name and these parameters, as the last lines of a file.
    fn def(signature: &str) -> String {
        format!("def {signature}:\n    pass\n")
    }

    #[test]
    fn three_calls_that_convert_one_argument_alike_are_one_low_finding_at_the_definition() {
        let source = format!("{}{LOAD}", converting(3));
        let found = python_findings(impedance_mismatch, &source, &Options::default());

        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (3, 0, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Impedance mismatch: 3 of 3 calls to 'load' in this file pass argument 2 as 'canonical(…)' (lines 1, 2, 3). When callers agree on how they adapt to a function, its shape does not fit them: move the adaptation into the function."
        );
    }

    #[test]
    fn a_function_the_file_does_not_define_is_not_reported() {
        assert!(stated(&converting(3)).is_empty());
        assert!(stated(&format!("from store import load\n{}", converting(3))).is_empty());

        let on_a_module =
            "import store\n".to_owned() + &converting(3).replace("load", "store.load");
        assert!(stated(&on_a_module).is_empty());

        let constant =
            "a = getattr(x, k, None)\nb = getattr(y, j, None)\nc = getattr(z, i, None)\n";
        assert!(stated(constant).is_empty());
        assert_eq!(
            stated(&format!("{}{}", constant, def("getattr(o, k, d)"))).len(),
            1
        );
    }

    #[test]
    fn a_method_called_on_a_value_is_not_reported_even_when_the_file_defines_one_of_that_name() {
        let source = "class Store:\n    def put(self, key, value):\n        pass\na.put(k, encode(x))\na.put(j, encode(y))\na.put(i, encode(z))\n";
        assert!(stated(source).is_empty());
    }

    #[test]
    fn a_function_imported_under_the_name_of_a_definition_is_not_reported() {
        let source = format!("{LOAD}from store import load\n{}", converting(3));
        assert!(stated(&source).is_empty());
    }

    #[test]
    fn two_agreeing_calls_are_too_few() {
        assert!(stated(&format!("{}{LOAD}", converting(2))).is_empty());
    }

    #[test]
    fn three_of_four_calls_agree_and_three_of_five_do_not() {
        let three_of_four = format!("{}load(wheel, name)\n", converting(3));
        assert_eq!(stated(&format!("{three_of_four}{LOAD}")).len(), 1);

        let three_of_five = format!("{three_of_four}load(wheel, other)\n{LOAD}");
        assert!(stated(&three_of_five).is_empty());
    }

    #[test]
    fn calls_past_the_third_are_counted_and_not_named() {
        assert_eq!(
            stated(&format!("{}{LOAD}", converting(5))),
            [(
                5,
                "Impedance mismatch: 5 of 5 calls to 'load' in this file pass argument 2 as 'canonical(…)' (lines 1, 2, 3 and 2 more)"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_constant_and_a_method_without_arguments_are_adaptations_too() {
        let padded = format!(
            "{}{}",
            "pad(day, 2)\npad(month, 2)\npad(hour, 2)\n",
            def("pad(part, width)")
        );
        assert_eq!(
            stated(&padded)[0].1,
            "Impedance mismatch: 3 of 3 calls to 'pad' in this file pass argument 2 as '2' (lines 1, 2, 3)"
        );
        let shown = format!(
            "{}{}",
            "show(out, a.strip())\nshow(out, b.strip())\nshow(out, c.d.strip())\n",
            def("show(out, text)")
        );
        assert_eq!(
            stated(&shown)[0].1,
            "Impedance mismatch: 3 of 3 calls to 'show' in this file pass argument 2 as '….strip()' (lines 1, 2, 3)"
        );
    }

    #[test]
    fn the_only_argument_of_a_function_is_an_adaptation_too() {
        let source = format!(
            "{}{}",
            "wrap(encode(a))\nwrap(encode(b))\nwrap(encode(c))\n",
            def("wrap(value)")
        );
        assert_eq!(
            stated(&source),
            [(
                3,
                "Impedance mismatch: 3 of 3 calls to 'wrap' in this file pass argument 1 as 'encode(…)' (lines 1, 2, 3)"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn an_argument_passed_by_name_is_known_by_its_name_at_any_position() {
        let source = format!(
            "{}{}",
            "run(a, quiet=True)\nrun(b, c, quiet=True)\nrun(quiet=True)\n",
            def("run(*parts, quiet)")
        );
        assert_eq!(
            stated(&source)[0].1,
            "Impedance mismatch: 3 of 3 calls to 'run' in this file pass 'quiet' as 'True' (lines 1, 2, 3)"
        );

        let kotlin = "fun f() {\n    openStore(a, create = false)\n    openStore(b, create = false)\n    openStore(c, create = false)\n}\nfun openStore(path: String, create: Boolean) {}\n";
        let found = kotlin_findings(impedance_mismatch, kotlin, &Options::default());
        assert!(found[0].message.contains("pass 'create' as 'false'"));
    }

    #[test]
    fn further_agreements_of_one_function_are_named_after_the_one_with_the_most_calls() {
        let calls = "open_store(a, \"r\", lock=False)\nopen_store(b, \"r\", lock=False)\nopen_store(c, \"r\", lock=False)\nopen_store(d, \"r\")\n";
        assert_eq!(
            stated(&format!("{}{}", calls, def("open_store(path, mode, lock=True)"))),
            [(
                4,
                "Impedance mismatch: 4 of 4 calls to 'open_store' in this file pass argument 2 as '\"r\"' (lines 1, 2, 3 and 1 more), and 3 pass 'lock' as 'False'"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn an_argument_and_the_result_of_one_function_are_named_in_one_message() {
        let calls = "a = load(w, 0).unwrap()\nb = load(v, 0).unwrap()\nc = load(u, 0).unwrap()\n";
        assert_eq!(
            stated(&format!("{calls}{LOAD}"))[0].1,
            "Impedance mismatch: 3 of 3 calls to 'load' in this file pass argument 2 as '0' (lines 1, 2, 3), and 3 handle the result with '.unwrap()'"
        );
    }

    #[test]
    fn findings_follow_the_order_of_the_definitions() {
        let source = "def zip_up(a, b):\n    pass\ndef add(a, b):\n    pass\nadd(a, f(x))\nadd(b, f(x))\nadd(c, f(x))\nzip_up(a, g(x))\nzip_up(b, g(x))\nzip_up(c, g(x))\n";
        let found = stated(source);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].1.contains("'zip_up'") && found[0].0 == 0,
            "{found:?}"
        );
        assert!(found[1].1.contains("'add'") && found[1].0 == 2, "{found:?}");
    }

    #[test]
    fn a_long_constant_is_cut_in_the_message() {
        let text = "x".repeat(60);
        let calls = format!("log(a, \"{text}\")\n").repeat(3);
        let claim = &stated(&format!("{}{}", calls, def("log(a, text)")))[0].1;
        assert!(
            claim.contains(&format!("'\"{}…'", "x".repeat(39))),
            "{claim}"
        );
    }

    #[test]
    fn constants_that_differ_past_where_a_message_cuts_them_do_not_agree() {
        let shared = "y".repeat(50);
        let calls: String = ["one", "two", "three"]
            .iter()
            .map(|end| format!("log(a, \"{shared} {end}\")\n"))
            .collect();
        assert!(stated(&format!("{}{}", calls, def("log(a, text)"))).is_empty());
    }

    #[test]
    fn calls_on_one_line_name_the_line_once() {
        let source = format!(
            "{}{}",
            "a = [guess(x)[0], guess(y)[0], guess(z)[0]]\n",
            def("guess(path)")
        );
        assert_eq!(
            stated(&source)[0].1,
            "Impedance mismatch: 3 of 3 calls to 'guess' in this file handle the result with '[0]' (line 1)"
        );
    }

    #[test]
    fn the_fewest_calls_and_the_least_share_come_from_the_options() {
        let with = |min_calls: i64, min_share: f64, calls: &str| {
            let options = Options {
                impedance_mismatch: ImpedanceMismatchOptions {
                    min_calls,
                    min_share,
                },
                ..Options::default()
            };
            python_findings(impedance_mismatch, &format!("{calls}{LOAD}"), &options).len()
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
    fn a_test_file_and_a_test_scope_yield_nothing() {
        let source = format!("{}{LOAD}", converting(3));
        let in_test_file = python_findings_in(
            "test_load.py",
            impedance_mismatch,
            &source,
            &Options::default(),
        );
        assert!(in_test_file.is_empty());

        let in_test_module = "#[cfg(test)]\nmod tests {\n    fn load(w: &W, n: N) {}\n    fn t() {\n        load(w, canonical(a));\n        load(w, canonical(b));\n        load(w, canonical(c));\n    }\n}\n";
        assert!(rust_findings(impedance_mismatch, in_test_module, &Options::default()).is_empty());
        let in_production = in_test_module.replace("#[cfg(test)]\nmod tests", "mod store");
        assert_eq!(
            rust_findings(impedance_mismatch, &in_production, &Options::default()).len(),
            1
        );
    }

    // Which function a call calls.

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

        let on_a_field = calls.replace("self.send", "self.peer.send");
        let with_the_method = format!("{on_a_field}    def send(self, message):\n        pass\n");
        assert!(stated(&with_the_method).is_empty());
    }

    #[test]
    fn the_same_method_name_in_two_types_is_two_functions_each_reported_at_its_definition() {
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
    fn a_plain_call_is_not_a_call_of_a_method_of_the_same_name() {
        let source = "class Store:\n    def len(self, value):\n        pass\n    def fill(self, a, b, c):\n        self.len(encode(a))\n        self.len(encode(b))\n        self.len(encode(c))\n        len(encode(a))\n        len(encode(b))\n        len(encode(c))\n";
        let found = stated(source);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].1.contains("3 of 3 calls to 'self.len'"),
            "{found:?}"
        );
    }

    #[test]
    fn overloads_with_different_arity_are_reported_apart() {
        let source = "def parse(value):\n    return value\ndef parse(value, mode):\n    return value\nparse(canonical(a))\nparse(canonical(b))\nparse(canonical(c))\nparse(a, canonical(b))\nparse(c, canonical(d))\nparse(e, canonical(f))\n";
        let found = stated(source);

        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].0, 0);
        assert_eq!(found[1].0, 2);
        assert!(found[0].1.contains("argument 1 as 'canonical(…)'"));
        assert!(found[1].1.contains("argument 2 as 'canonical(…)'"));
    }

    #[test]
    fn calls_that_two_definitions_could_take_are_not_reported() {
        let calls = "parse(encode(a))\nparse(encode(b))\nparse(encode(c))\n";
        let same_arity =
            format!("def parse(value):\n    pass\ndef parse(value):\n    pass\n{calls}");
        assert!(stated(&same_arity).is_empty());

        for other in ["v, mode=None", "v, *rest", "v, *rest: int", "v, **options"] {
            let source = format!("def parse(v):\n    pass\ndef parse({other}):\n    pass\n{calls}");
            assert!(stated(&source).is_empty(), "{other}");
        }

        let overloaded = format!(
            "@overload\ndef parse(v): ...\n@overload\ndef parse(v, mode): ...\ndef parse(v, mode=None):\n    return v\n{calls}"
        );
        assert!(stated(&overloaded).is_empty());
    }

    #[test]
    fn one_call_that_is_not_proven_leaves_every_call_of_the_name_out() {
        let source = "def parse(v):\n    pass\ndef parse(v, mode):\n    pass\nparse(encode(a))\nparse(encode(b))\nparse(encode(c))\nparse(*rest)\n";
        assert!(stated(source).is_empty());
    }

    #[test]
    fn methods_with_different_arity_are_reported_apart_within_their_type() {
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
    fn same_named_functions_in_different_modules_are_reported_apart() {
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

    #[test]
    fn a_function_called_from_a_module_that_imports_it_is_not_reported() {
        let source = "fn parse(v: &str) {}\nfn f() {\n    parse(encode(a));\n    parse(encode(b));\n}\nmod first {\n    use super::parse;\n    fn f() {\n        parse(encode(a));\n        parse(encode(b));\n    }\n}\n";
        assert!(rust_findings(impedance_mismatch, source, &Options::default()).is_empty());
    }

    #[test]
    fn a_cpp_overload_with_a_default_or_variadic_parameter_is_not_ruled_out() {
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
            assert!(of(&source).is_empty(), "{other}");
        }
        let fixed = format!("void parse(int v) {{}}\nvoid parse(int v, int m) {{}}\n{calls}");
        assert_eq!(
            of(&fixed),
            [(
                0,
                "3 of 3 calls to 'parse' pass argument 1 as 'encode(…)'".to_owned()
            )]
        );
    }

    #[test]
    fn overloads_called_by_their_plain_name_inside_their_type_are_reported_apart() {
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

        let with_params = "class S {\nvoid Put(string v) {}\nvoid Put(params string[] v) {}\nvoid Fill() {\nPut(Encode(a));\nPut(Encode(b));\nPut(Encode(c));\n}\n}\n";
        assert!(csharp_findings(impedance_mismatch, with_params, &options).is_empty());
    }

    #[test]
    fn a_fsharp_function_that_takes_a_tuple_is_reported_apart_in_each_module() {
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
        assert!(stated(method).is_empty());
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
            fsharp_findings(impedance_mismatch, &source, &Options::default()).len()
        };
        assert_eq!(of(&before), 2);
        assert_eq!(of(&after), 0);
    }

    #[test]
    fn erlang_functions_of_one_name_and_different_arity_are_different_functions() {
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

        let in_another_module = source.replace("wrap(trim(", "store:wrap(trim(");
        assert!(
            erlang_findings(impedance_mismatch, &in_another_module, &Options::default()).is_empty()
        );
    }

    #[test]
    fn a_rust_import_of_every_name_replaces_no_definition() {
        let load = "fn load(w: &W, n: N) {}\nfn f() {\n    load(w, canon(a));\n    load(w, canon(b));\n    load(w, canon(c));\n}\n";
        for after in [
            "fn g(k: Kind) -> u8 { use Kind::*; match k { A => 1, B => 2 } }\n",
            "use other::*;\n",
        ] {
            let source = format!("{load}{after}");
            let found = rust_findings(impedance_mismatch, &source, &Options::default());
            assert_eq!(found.len(), 1, "{after}");
        }
        let by_name = format!("{load}use other::load;\n");
        assert!(rust_findings(impedance_mismatch, &by_name, &Options::default()).is_empty());
    }

    #[test]
    fn a_fsharp_method_called_on_its_own_object_is_a_function_of_its_type() {
        let options = Options::default();
        let store = |name: &str| {
            format!(
                "type {name}() =\n    member this.Record(key, value) = value\n    member this.Fill(a, b, c) =\n        this.Record(a, canonical a)\n        this.Record(b, canonical b)\n        this.Record(c, canonical c)\n"
            )
        };
        let source = format!("module M\n{}{}", store("Store"), store("Cache"));
        let claim = "3 of 3 calls to 'this.Record' pass argument 2 as 'canonical(…)'".to_owned();
        assert_eq!(
            claims(fsharp_findings(impedance_mismatch, &source, &options)),
            [(2, claim.clone()), (8, claim)]
        );

        // A method of another type, a function, or an interface's method is not what it calls.
        let method = "    member this.Record(key, value) = value\n";
        let calls_only = store("Store").replace(method, "");
        for other in [
            format!("type Other() =\n{method}"),
            "let Record (key, value) = value\n".to_owned(),
        ] {
            let source = format!("module M\n{other}{calls_only}");
            let found = fsharp_findings(impedance_mismatch, &source, &options);
            assert!(found.is_empty(), "{other}");
        }
        let of_an_interface = format!(
            "module M\n{calls_only}    interface IRecord with\n        member this.Record(key, value) = value\n"
        );
        assert!(fsharp_findings(impedance_mismatch, &of_an_interface, &options).is_empty());
    }

    #[test]
    fn a_fsharp_function_in_a_type_is_what_its_members_call_by_the_plain_name() {
        let source = "module M\ntype Store() =\n    let load w n = n\n    member this.Load w n = n\n    member this.Fill(a, b, c) =\n        let x = load a (canonical a)\n        let y = load a (canonical b)\n        load a (canonical c)\n";
        let found = fsharp_findings(impedance_mismatch, source, &Options::default());
        let lines: Vec<usize> = found.iter().map(|finding| finding.line).collect();
        assert_eq!(lines, [2]);
    }

    #[test]
    fn a_fsharp_function_defined_with_and_is_not_nested_in_itself() {
        let source = "module M\n\nlet rec load w n = n\n\nand other a b = a\n\nlet f w a b c =\n    load w (canon a)\n    load w (canon b)\n    load w (canon c)\n";
        let found = claims(fsharp_findings(
            impedance_mismatch,
            source,
            &Options::default(),
        ));
        assert_eq!(
            found,
            [(
                2,
                "3 of 3 calls to 'load' pass argument 2 as 'canon(…)'".to_owned()
            )]
        );
    }

    #[test]
    fn a_cpp_method_written_outside_its_class_belongs_to_the_class_it_names() {
        let lines = |source: &str| -> Vec<usize> {
            cpp_findings(impedance_mismatch, source, &Options::default())
                .iter()
                .map(|finding| finding.line)
                .collect()
        };
        let calls = "put(w, enc(a)); this->put(w, enc(a)); put(w, enc(b)); this->put(w, enc(b)); put(w, enc(c)); this->put(w, enc(c));";
        let outside =
            format!("void Store::put(int w, int n) {{}}\nvoid Store::fill() {{ {calls} }}\n");
        // One finding for each way the calls are written.
        assert_eq!(lines(&outside), [0, 0]);
        assert_eq!(lines(&format!("namespace ns {{\n{outside}}}\n")), [1, 1]);
        assert_eq!(
            lines(&outside.replace("Store::fill", "Store::Inner::fill")),
            [0]
        );

        let in_the_class = format!(
            "namespace ns {{\nclass Store {{\nvoid put(int w, int n) {{}}\n}};\n}}\nvoid ns::Store::fill() {{ {calls} }}\n"
        );
        assert_eq!(lines(&in_the_class), [2, 2]);

        let of_a_template = format!(
            "template <class T> void Box<T>::put(int w, std::string n) {{}}\ntemplate <class T> void Box<T>::fill() {{ {calls} }}\n"
        );
        assert_eq!(lines(&of_a_template), [0, 0]);

        let of_another_class = outside.replace("Store::put", "Cache::put");
        assert!(lines(&of_another_class).is_empty());
    }

    #[test]
    fn classes_of_one_name_in_two_cpp_functions_are_two_types() {
        let function = |name: &str| {
            format!(
                "void {name}() {{\nstruct Local {{\nvoid put(int v) {{}}\nvoid fill() {{ this->put(enc(a)); this->put(enc(b)); this->put(enc(c)); }}\n}};\n}}\n"
            )
        };
        let source = format!("{}{}", function("f"), function("g"));
        let found = cpp_findings(impedance_mismatch, &source, &Options::default());
        let lines: Vec<usize> = found.iter().map(|finding| finding.line).collect();
        assert_eq!(lines, [2, 8]);
    }

    #[test]
    fn a_parameter_no_call_passes_is_not_counted() {
        let options = Options::default();
        let calls = "void f() { get().trim(); get().trim(); get().trim(); }\n";
        let cpp = format!("Text get(void) {{}}\n{calls}");
        assert_eq!(cpp_findings(impedance_mismatch, &cpp, &options).len(), 1);
        let takes_one = cpp.replace("(void)", "(char)");
        assert!(cpp_findings(impedance_mismatch, &takes_one, &options).is_empty());

        let typescript = "function load(this: Ctx, w: W, n: string) {}\nload(w, canonical(a));\nload(w, canonical(b));\nload(w, canonical(c));\n";
        assert_eq!(
            typescript_findings(impedance_mismatch, typescript, &options).len(),
            1
        );
    }

    #[test]
    fn a_kotlin_lambda_that_writes_no_parameters_may_take_one() {
        let of = |lambda: &str| {
            let source = format!(
                "val wrap = {lambda}\nfun f() {{\n    wrap(canon(a))\n    wrap(canon(b))\n    wrap(canon(c))\n}}\n"
            );
            kotlin_findings(impedance_mismatch, &source, &Options::default()).len()
        };
        assert_eq!(of("{ it + 1 }"), 1);
        assert_eq!(of("{ x: Int -> x + 1 }"), 1);
        assert_eq!(of("{ -> 1 }"), 0);
    }

    // What an adaptation is.

    #[test]
    fn a_function_or_a_method_the_language_dictates_is_no_adaptation() {
        let moved = "void add(Index& index, Key key) {}\nvoid f() {\n    add(index, std::move(a));\n    add(index, std::move(b));\n    add(index, std::move(c));\n}\n";
        assert!(cpp_findings(impedance_mismatch, moved, &Options::default()).is_empty());

        // A function or a method of the project's own that is named like one is a conversion.
        for own in ["move(@)", "@.move()"] {
            let source = ["a", "b", "c"]
                .iter()
                .fold(moved.to_owned(), |source, name| {
                    source.replace(&format!("std::move({name})"), &own.replace('@', name))
                });
            assert_eq!(
                cpp_findings(impedance_mismatch, &source, &Options::default()).len(),
                1,
                "{own}"
            );
        }

        let shared = "fn add(index: &mut Index, key: Key) {}\nfn f() {\n    add(index, Arc::clone(&a));\n    add(index, Arc::clone(&b));\n    add(index, Arc::clone(&c));\n}\n";
        assert!(rust_findings(impedance_mismatch, shared, &Options::default()).is_empty());

        let with = |method: &str| {
            let source = ["a", "b", "c"]
                .iter()
                .fold(shared.to_owned(), |source, name| {
                    source.replace(
                        &format!("Arc::clone(&{name})"),
                        &format!("{name}.{method}()"),
                    )
                });
            rust_findings(impedance_mismatch, &source, &Options::default()).len()
        };
        assert_eq!(with("as_str"), 0);
        assert_eq!(with("clone"), 0);
        assert_eq!(with("to_owned"), 0);
        assert_eq!(with("to_string"), 1);
    }

    #[test]
    fn a_constructor_that_gives_a_value_its_type_is_no_adaptation() {
        let wrapped = "module M\n\nlet join dir path = path\n\nlet f a b c =\n    join dir (Path a)\n    join dir (Path b)\n    join dir (Path c)\n";
        assert!(fsharp_findings(impedance_mismatch, wrapped, &Options::default()).is_empty());

        let converted = wrapped.replace("Path ", "Path.GetFileName ");
        assert_eq!(
            fsharp_findings(impedance_mismatch, &converted, &Options::default()).len(),
            1
        );

        let variant = "fn push(queue: &mut Queue, job: Job) {}\nfn f() {\n    push(queue, Job::Expand(a));\n    push(queue, Job::Expand(b));\n    push(queue, Job::Expand(c));\n}\n";
        assert!(rust_findings(impedance_mismatch, variant, &Options::default()).is_empty());
    }

    #[test]
    fn a_piped_value_is_the_last_argument_of_the_call_it_is_piped_into() {
        let piped = "module M\n\nlet load w name = name\n\nlet f a b c =\n    a |> canonical |> load w\n    b |> canonical |> load w\n    load w (canonical c)\n";
        let found = fsharp_findings(impedance_mismatch, piped, &Options::default());
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .contains("3 of 3 calls to 'load' in this file pass argument 2 as 'canonical(…)'")
        );
    }

    #[test]
    fn a_method_invoked_on_the_result_is_an_adaptation_with_or_without_arguments() {
        let of = |calls: &str| stated(&format!("{}{}", calls, def("find(key)")));
        assert_eq!(
            of("a = find(x).strip()\nb = find(y).strip()\nc = find(z).strip()\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'find' in this file handle the result with '.strip()' (lines 1, 2, 3)"
        );
        assert_eq!(
            of("a = find(x).get(k)\nb = find(y).get(k)\nc = (find(z)\n    .get(k))\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'find' in this file handle the result with '.get(k)' (lines 1, 2, 3)"
        );
        assert!(of("a = find(x).get(k)\nb = find(y).get(j)\nc = find(z).get(i)\n").is_empty());
    }

    #[test]
    fn a_constant_index_into_the_result_is_an_adaptation_and_a_varying_one_is_not() {
        let of = |calls: &str| stated(&format!("{}{}", calls, def("guess(path)")));
        assert_eq!(
            of("a = guess(x)[0]\nb = guess(y)[0]\nc = guess(z)[0]\n")[0].1,
            "Impedance mismatch: 3 of 3 calls to 'guess' in this file handle the result with '[0]' (lines 1, 2, 3)"
        );
        assert!(of("a = guess(x)[i]\nb = guess(y)[i]\nc = guess(z)[i]\n").is_empty());
    }

    #[test]
    fn a_result_that_is_used_in_different_ways_or_only_named_is_no_adaptation() {
        let of = |calls: &str| stated(&format!("{}{}", calls, def("find(key)")));
        assert!(of("a = find(x).strip()\nb = find(y).lower()\nc = find(z)\n").is_empty());
        assert!(of("a = find(x).name\nb = find(y).name\nc = find(z).name\n").is_empty());
        assert!(of("a = not find(x)\nb = not find(y)\nc = not find(z)\n").is_empty());
    }

    #[test]
    fn a_question_mark_an_await_and_parentheses_are_looked_through() {
        let source = "fn parse(text: &str) -> Parsed {}\nfn f() {\n    let a = parse(x)?.len();\n    let b = (parse(y)).len();\n    let c = parse(z).await?.len();\n}\n";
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
        let cloned = "fn load(key: Key) -> Value {}\nfn f() {\n    let a = load(x).clone();\n    let b = load(y).clone();\n    let c = load(z).clone();\n}\n";
        assert!(rust_findings(impedance_mismatch, cloned, &Options::default()).is_empty());

        let converted = cloned.replace(".clone()", ".map_err(Failure::Analysis)?");
        let found = rust_findings(impedance_mismatch, &converted, &Options::default());
        assert!(found[0].message.contains(
            "calls to 'load' in this file handle the result with '.map_err(Failure::Analysis)'"
        ));
    }

    #[test]
    fn a_result_piped_into_a_function_or_given_a_method_is_handled_in_fsharp() {
        let piped = "module M\n\nlet find key = key\n\nlet f a b c =\n    [ find a |> Option.defaultValue 0\n      find b |> Option.defaultValue 0\n      find c |> Option.defaultValue 0\n      find c |> Fable.IdentExpr ]\n";
        let found = fsharp_findings(impedance_mismatch, piped, &Options::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains(
            "3 of 4 calls to 'find' in this file handle the result with '|> Option.defaultValue 0'"
        ));

        let method = "module M\n\nlet find key = key\n\nlet f a b c =\n    [ (find a).Trim()\n      (find b).Trim()\n      (find c).Trim() ]\n";
        let found = fsharp_findings(impedance_mismatch, method, &Options::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .message
                .contains("handle the result with '.Trim()'")
        );
    }

    #[test]
    fn the_result_of_a_constructor_is_not_read() {
        let built = "impl Builder {\n    fn new(key: Key) -> Self {}\n    fn f() {\n        let a = Self::new(x).configure(c);\n        let b = Self::new(y).configure(c);\n        let c = Self::new(z).configure(c);\n    }\n}\n";
        assert!(rust_findings(impedance_mismatch, built, &Options::default()).is_empty());

        let made = built.replace("new", "make");
        assert_eq!(
            rust_findings(impedance_mismatch, &made, &Options::default()).len(),
            1
        );
    }
}
