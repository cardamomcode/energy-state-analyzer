//! # Impedance mismatch
//!
//! Reports a function whose callers in one file agree on how they adapt to it: most of them
//! convert the same argument in the same way, or pass the same constant. The agreement is
//! evidence that the function's shape does not fit its callers. Test code is left out.
//!
//! Reading path: `adaptations` (how one call adapts) → `agreements` (what the calls of one callee
//! agree on) → `impedance_mismatch` (one finding per callee).

use std::collections::BTreeMap;

use esa_grammars::Node;

use super::callables::callables;
use super::test_code::TestCode;
use crate::analyze::Document;
use crate::languages::{Argument, CallSite, CallableRole};
use crate::traversal::{Step, named_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// The fewest calls of one callee, in one file, that can agree.
const MIN_CALLS: usize = 3;
/// The share of a callee's calls that must adapt in the same way, as a fraction.
const MIN_SHARE: (usize, usize) = (3, 4);
/// How many agreeing calls a message names by line.
const LINES_NAMED: usize = 3;
/// The longest constant a message quotes in full, in characters.
const QUOTED_LENGTH: usize = 40;

/// Which argument of a call an adaptation is made to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    /// The argument at this zero-based position.
    Position(usize),
    /// The argument passed by this name.
    Label(String),
}

/// One adaptation a call site makes: the argument, and how it is written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Adaptation {
    slot: Slot,
    /// The adaptation in full: `canonicalize_name(…)`, `….to_string()`, `"0"`. Calls agree on
    /// an adaptation when this text is the same; a message quotes it shortened.
    written: String,
}

/// One call of a callee and the adaptations it makes.
struct Call<'tree> {
    node: Node<'tree>,
    adaptations: Vec<Adaptation>,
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
/// invariant: a test file yields nothing, and a test scope in a production file adds no calls.
pub fn impedance_mismatch(document: &Document) -> Vec<Violation> {
    let test_code = TestCode::new(false);
    if test_code.exempts_file(document) {
        return Vec::new();
    }
    let definitions = definitions_by_name(document);
    let mut calls_by_callee: BTreeMap<Callee, Vec<Call>> = BTreeMap::new();
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if test_code.exempts_scope(document, node) {
            steps.skip_children();
            continue;
        }
        if let Some((callee, call)) = named_call(node, &definitions, document) {
            calls_by_callee.entry(callee).or_default().push(call);
        }
    }
    let mut findings: Vec<Violation> = calls_by_callee
        .iter()
        .filter_map(|(callee, calls)| {
            let agreed = agreements(calls);
            let first = agreed.first()?;
            let anchor = match callee.definitions(&definitions, document)[..] {
                [only] => only.anchor,
                _ => first.calls[0].node,
            };
            Some(Violation::new(
                Rule::ImpedanceMismatch,
                Severity::Low,
                document.parsed.start_of(anchor),
                message(&callee.name, calls.len(), &agreed, document),
            ))
        })
        .collect();
    findings.sort_by_key(|finding| (finding.line, finding.column));
    findings
}

/// The call a node is, with the adaptations it makes, when it calls a callee that has a name.
fn named_call<'tree>(
    node: Node<'tree>,
    definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
    document: &Document,
) -> Option<(Callee, Call<'tree>)> {
    let site = (document.language.call_site)(node, document.parsed)?;
    let callee = Callee::of(site.name.clone()?, node, document);
    let is_defined_here = !callee.definitions(definitions, document).is_empty();
    let adaptations = adaptations(&site, is_defined_here, document);
    Some((callee, Call { node, adaptations }))
}

/// The type a node is written in: the innermost class, or what the language has for one.
/// `None` outside every type.
fn enclosing_type(node: Node, document: &Document) -> Option<usize> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if (document.language.is_class_definition)(ancestor) {
            return Some(ancestor.id());
        }
        current = ancestor.parent();
    }
    None
}

/// What the calls of a document are grouped by: the name a function is called by and, for a
/// method called on its own object, the type the call is written in.
///
/// invariant: `self.put` in two classes is two callees, since each class has its own `put`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Callee {
    name: String,
    /// The type a call on the method's own object is written in; `None` for any other call.
    own_type: Option<Option<usize>>,
}

impl Callee {
    fn of(name: String, call: Node, document: &Document) -> Self {
        let on_own_object = document
            .language
            .own_receiver_prefixes
            .iter()
            .any(|prefix| name.starts_with(prefix));
        Self {
            own_type: on_own_object.then(|| enclosing_type(call, document)),
            name,
        }
    }

    /// The definitions in the document this callee can be: for a method called on its own
    /// object, those of that name in the type the call is written in, and for any other call,
    /// every function of that name.
    ///
    /// decision: a call on the method's own object is never matched to a function outside its
    /// type. `self.send(…)` does not call a module-level `send`.
    fn definitions<'defined, 'tree>(
        &self,
        definitions: &'defined BTreeMap<String, Vec<Definition<'tree>>>,
        document: &Document,
    ) -> Vec<&'defined Definition<'tree>> {
        let plain_name = document
            .language
            .own_receiver_prefixes
            .iter()
            .find_map(|prefix| self.name.strip_prefix(prefix))
            .unwrap_or(&self.name);
        definitions
            .get(plain_name)
            .into_iter()
            .flatten()
            .filter(|definition| {
                self.own_type
                    .is_none_or(|own_type| definition.own_type == own_type)
            })
            .collect()
    }
}

/// One function the document defines or binds to a name.
struct Definition<'tree> {
    anchor: Node<'tree>,
    /// The type the function is defined in; `None` outside every type.
    own_type: Option<usize>,
}

/// The functions the document defines or binds to a name, by that name, in source order.
///
/// invariant: where functions of one name and different numbers of parameters are different
/// functions, the name ends in the number, as a call site writes it: `load/2`.
fn definitions_by_name<'tree>(
    document: &Document<'tree>,
) -> BTreeMap<String, Vec<Definition<'tree>>> {
    let mut definitions: BTreeMap<String, Vec<Definition>> = BTreeMap::new();
    for callable in callables(document) {
        if callable.role == CallableRole::InlineAnonymous {
            continue;
        }
        if let Some(name) = callable.binding_name {
            let name = match document.language.names_by_arity {
                true => format!("{name}/{}", callable.parameters.len()),
                false => name,
            };
            definitions.entry(name).or_default().push(Definition {
                anchor: callable.anchor,
                own_type: enclosing_type(callable.anchor, document),
            });
        }
    }
    definitions
}

/// The adaptations a call makes, at most one per argument.
///
/// decision: a call's only argument, passed by position, is an adaptation only when the
/// document defines the callee. `Some(count.into())` and `list(found.values())` compose two
/// functions, and syntax cannot tell a general container, which has no other shape to take,
/// from a function of the project. A definition in the same file is the evidence there is.
fn adaptations(site: &CallSite, is_defined_here: bool, document: &Document) -> Vec<Adaptation> {
    let is_sole = site.arguments.len() == 1;
    site.arguments
        .iter()
        .enumerate()
        .filter(|(_, argument)| !is_sole || is_defined_here || argument.label.is_some())
        .filter_map(|(position, argument)| {
            let written =
                conversion(argument, document).or_else(|| constant(argument.value, document))?;
            let slot = match &argument.label {
                Some(label) => Slot::Label(label.clone()),
                None => Slot::Position(position),
            };
            Some(Adaptation { slot, written })
        })
        .collect()
}

/// The conversion an argument is the result of: a call of a named function with the value as its
/// only argument, `canonicalize(name)` or `json.dumps(record)`, or a call of a method on the
/// value with no arguments, `title.strip()`.
///
/// invariant: a method or a function the language dictates at a call site, such as a Rust
/// `clone` or a C++ `std::move`, is no conversion, and neither is a constructor that only gives a value its type, such as an F#
/// union case.
fn conversion(argument: &Argument, document: &Document) -> Option<String> {
    let inner = (document.language.call_site)(argument.value, document.parsed)?;
    match (&inner.name, &inner.method, inner.arguments.as_slice()) {
        (_, Some(method), [])
            if !document
                .language
                .dictated_methods
                .contains(&method.as_str()) =>
        {
            Some(format!("….{method}()"))
        }
        (Some(name), _, [only])
            if only.label.is_none()
                && !(document.language.is_constructor_name)(name)
                && !document
                    .language
                    .dictated_functions
                    .contains(&name.as_str()) =>
        {
            let function = match document.language.names_by_arity {
                true => name
                    .rsplit_once('/')
                    .map_or(name.as_str(), |(function, _)| function),
                false => name,
            };
            Some(format!("{function}(…)"))
        }
        _ => None,
    }
}

/// The text of a constant as written: a number, a string, a boolean, or the language's null. A
/// node that only wraps one literal is that literal.
///
/// invariant: the whole text, so that two constants are the same only when they are written
/// the same. A message shortens it.
fn constant(value: Node, document: &Document) -> Option<String> {
    let language = document.language;
    let mut node = value;
    loop {
        let kind = node.kind();
        let text = document.parsed.text_of(node);
        let is_literal = language.kinds.number_literals.contains(&kind)
            || language.kinds.string_literals.contains(&kind)
            || (language.is_boolean_literal)(node, document.parsed)
            || language.null_literals.contains(&text.as_str());
        if is_literal {
            return Some(text);
        }
        match named_children(node).as_slice() {
            [only] if node.child_count() == 1 => node = *only,
            _ => return None,
        }
    }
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
/// invariant: an agreement holds at least `MIN_CALLS` calls and at least `MIN_SHARE` of all calls
/// of the callee.
fn agreements<'calls, 'tree>(calls: &'calls [Call<'tree>]) -> Vec<Agreement<'calls, 'tree>> {
    let mut by_adaptation: BTreeMap<&Adaptation, Vec<&Call>> = BTreeMap::new();
    for call in calls {
        for adaptation in &call.adaptations {
            by_adaptation.entry(adaptation).or_default().push(call);
        }
    }
    let (numerator, denominator) = MIN_SHARE;
    let mut agreed: Vec<Agreement> = by_adaptation
        .into_iter()
        .filter(|(_, agreeing)| {
            agreeing.len() >= MIN_CALLS && agreeing.len() * denominator >= calls.len() * numerator
        })
        .map(|(adaptation, calls)| Agreement { adaptation, calls })
        .collect();
    agreed.sort_by_key(|agreement| std::cmp::Reverse(agreement.calls.len()));
    agreed
}

/// An adaptation as a clause of the message: which argument, and how it is written.
fn described(adaptation: &Adaptation) -> String {
    let written = shortened(&adaptation.written);
    match &adaptation.slot {
        Slot::Position(position) => {
            format!("argument {} as '{written}'", position + 1)
        }
        Slot::Label(label) => format!("'{label}' as '{written}'"),
    }
}

/// The one-based lines of the first agreeing calls, and how many more there are.
fn lines_named(calls: &[&Call], document: &Document) -> String {
    let lines: Vec<String> = calls
        .iter()
        .take(LINES_NAMED)
        .map(|call| (document.parsed.start_of(call.node).line + 1).to_string())
        .collect();
    match calls.len().saturating_sub(LINES_NAMED) {
        0 => format!("lines {}", lines.join(", ")),
        more => format!("lines {} and {more} more", lines.join(", ")),
    }
}

fn message(callee: &str, total: usize, agreed: &[Agreement], document: &Document) -> String {
    let first = &agreed[0];
    let further: String = agreed[1..]
        .iter()
        .map(|agreement| {
            format!(
                ", and {} pass {}",
                agreement.calls.len(),
                described(agreement.adaptation)
            )
        })
        .collect();
    format!(
        "Impedance mismatch: {} of {total} calls to '{callee}' in this file pass {} ({}){further}. When callers agree on how they adapt to a function, its shape does not fit them: move the adaptation into the function, or into one adapter when the function is not yours to change.",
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
        cpp_findings, erlang_findings, fsharp_findings, kotlin_findings, python_findings,
        python_findings_in, rust_findings,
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
