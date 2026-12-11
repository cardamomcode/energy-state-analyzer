//! # Primitive obsession
//!
//! Reports primitives standing in for domain types, per function: adjacent parameters of one
//! primitive type that a caller can swap, several boolean parameters, a lone boolean parameter
//! that selects a code path, and a variable compared against many string literals.

use esa_grammars::Node;

use super::callables::{function_heads, own_nodes};
use super::stringly_typed::stringly_typed_control_flow;
use crate::analyze::Document;
use crate::languages::structure::CallableRole;
use crate::languages::{FunctionHead, LanguageAdapter};
use crate::text::js_trim;
use crate::traversal::{Step, children, code_children, walk};
use crate::violation::{Rule, Severity, Violation};

/// More booleans than the two the blindness message spells out are shown by this suffix.
const SPELLED_OUT_BOOLEANS: usize = 2;

/// A parameter with a type annotation.
struct TypedParameterNode<'tree> {
    name: String,
    type_name: String,
    node: Node<'tree>,
    /// Whether it follows a keyword-only boundary, so no call can pass it by position.
    keyword_only: bool,
    /// Whether a call writes it in front of the callee, so it is never one of the arguments.
    is_receiver: bool,
    /// Whether the value it takes is a boolean, behind a borrow or a reference or not.
    is_boolean: bool,
}

impl TypedParameterNode<'_> {
    fn is_positional_boolean(&self) -> bool {
        self.is_boolean && !self.keyword_only && !self.is_receiver
    }
}

pub(super) fn finding(
    document: &Document,
    anchor: Node,
    severity: Severity,
    message: String,
) -> Violation {
    Violation::new(
        Rule::PrimitiveObsession,
        severity,
        document.parsed.start_of(anchor),
        message,
    )
}

/// The annotated parameters under a parameters node, in order. Parameters without an annotation
/// are left out, so two annotated parameters around one are adjacent here.
fn typed_parameters<'tree>(
    document: &Document,
    parameters: Node<'tree>,
) -> Vec<TypedParameterNode<'tree>> {
    let language = document.language;
    let mut keyword_only = false;
    let mut typed = Vec::new();
    for node in children(parameters) {
        if language.keyword_only_boundary_kinds.contains(&node.kind()) {
            keyword_only = true;
        } else if let Some(parameter) = (language.typed_parameter)(node, document.parsed) {
            let value = (language.value_type)(&parameter.type_name);
            let is_boolean = language.boolean_type_names.contains(&value);
            typed.push(TypedParameterNode {
                is_boolean,
                name: parameter.name,
                type_name: parameter.type_name,
                node,
                keyword_only,
                is_receiver: parameter.is_receiver,
            });
        }
    }
    typed
}

/// Whether a stated type is a primitive that a caller can swap with another of its kind.
///
/// invariant: the type behind a borrow is what is looked up, and a boolean is not swappable: it
/// is left to `boolean_blindness`.
fn is_swappable_type(language: &LanguageAdapter, stated: &str) -> bool {
    let value = (language.value_type)(stated);
    language.primitive_type_names.contains(&value) && !language.boolean_type_names.contains(&value)
}

/// A medium finding for each pair of adjacent parameters with the same non-boolean primitive
/// type, at the first of the pair.
///
/// invariant: the two stated types must be the same text, and the type behind a borrow is what
/// is looked up as a primitive: `(a: &str, b: &str)` is a pair, `(a: &str, b: String)` is not.
/// decision: a pair is exempt only when both are keyword-only. Optional named-argument syntax does
/// not stop a later positional call from swapping the values.
/// decision: where the language can force a parameter to be named, the message advises that
/// first, as `flag_argument` does: it is the smallest change that stops a positional swap.
/// decision: booleans are left to `boolean_blindness`, which does not depend on adjacency.
/// invariant: a boolean is told by the type of its value, so `&bool` and `const bool&` are
/// booleans too.
/// invariant: a receiver is in no pair, and neither separates the parameters after it nor counts
/// as a positional boolean: no call writes it among the arguments.
fn swap_risks(document: &Document, typed: &[TypedParameterNode]) -> Vec<Violation> {
    let language = document.language;
    let arguments: Vec<&TypedParameterNode> = typed
        .iter()
        .filter(|parameter| !parameter.is_receiver)
        .collect();
    arguments
        .windows(2)
        .filter_map(|pair| {
            let (first, second) = (pair[0], pair[1]);
            let swappable = first.type_name == second.type_name
                && is_swappable_type(language, &first.type_name)
                && !(first.keyword_only && second.keyword_only);
            swappable.then(|| {
                let distinct = language.distinct_type_advice;
                let advice = if language.keyword_only_boundary_kinds.is_empty() {
                    format!("{distinct} so the type checker catches it")
                } else {
                    format!("making both keyword-only (after a bare '*'), so every call names them; or {distinct} so the type checker catches it")
                };
                let message = format!(
                    "Primitive obsession: consecutive parameters '{}: {}' and '{}: {}' share the same primitive type — a caller can swap them and nothing will complain. Consider {advice}.",
                    first.name, first.type_name, second.name, second.type_name
                );
                finding(document, first.node, Severity::Medium, message)
            })
        })
        .collect()
}

/// A medium finding at each parameter whose type is a function type with adjacent parameters of
/// one non-boolean primitive type, such as `Callable[[int, int], bool]`.
///
/// decision: the callback type is where the fix can be made: one wrapper type in the signature
/// serves every callback written against it. So the function that takes the callback is flagged,
/// including for shapes a standard library also uses, such as `(value, index)`; code a project
/// writes should not repeat them.
/// decision: one finding per callback parameter, for its first such pair, at the parameter.
/// invariant: the pair rule is that of `swap_risks`: the same type text, a primitive behind any
/// borrow, and not a boolean.
fn callback_swap_risks(document: &Document, typed: &[TypedParameterNode]) -> Vec<Violation> {
    let language = document.language;
    typed
        .iter()
        .filter(|parameter| !parameter.is_receiver)
        .filter_map(|parameter| {
            let types = (language.callback_parameter_types)(&parameter.type_name)?;
            let pair = types
                .windows(2)
                .find(|pair| pair[0] == pair[1] && is_swappable_type(language, &pair[0]))?;
            let message = format!(
                "Primitive obsession: callback '{}: {}' takes consecutive '{}' parameters — every callback passed here can swap them and nothing will complain. Consider {} for the callback's parameters so the type checker catches it.",
                parameter.name, parameter.type_name, pair[0], language.distinct_type_advice
            );
            Some(finding(document, parameter.node, Severity::Medium, message))
        })
        .collect()
}

/// A medium finding at the first boolean when a signature takes two or more positional booleans,
/// adjacent or not.
///
/// decision: a keyword-only boolean is not counted — every call already has to name it — so
/// where the language has that boundary the message advises it first, as `flag_argument` does.
fn boolean_blindness(document: &Document, typed: &[TypedParameterNode]) -> Option<Violation> {
    let booleans: Vec<&TypedParameterNode> = typed
        .iter()
        .filter(|parameter| parameter.is_positional_boolean())
        .collect();
    let [first, _, ..] = booleans.as_slice() else {
        return None;
    };
    let names: Vec<&str> = booleans
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    let suffix = if booleans.len() > SPELLED_OUT_BOOLEANS {
        ", ..."
    } else {
        ""
    };
    let closed_set = document.language.closed_set_advice;
    let advice = if document.language.keyword_only_boundary_kinds.is_empty() {
        format!("{closed_set} for the valid combinations instead of independent booleans")
    } else {
        format!(
            "making them keyword-only (after a bare '*'), so every call names them; or {closed_set} for the valid combinations instead of independent booleans"
        )
    };
    let message = format!(
        "Boolean blindness: this signature takes {} boolean parameters ({}), adjacent or not — a call site like f(true, false{suffix}) doesn't say which flag is which, and combinations invalid in this domain still type-check. Consider {advice}.",
        booleans.len(),
        names.join(", ")
    );
    Some(finding(document, first.node, Severity::Medium, message))
}

/// Whether the text in front of an expression and the text after it only wrap it: nothing but
/// parentheses, blanks, and at most one negation in front.
fn only_wraps((before, after): (&str, &str), negations: &[&str]) -> bool {
    let bare = |text: &str| -> String {
        text.chars()
            .filter(|character| !character.is_whitespace() && !"()".contains(*character))
            .collect()
    };
    let before = bare(before);
    bare(after).is_empty() && (before.is_empty() || negations.contains(&before.as_str()))
}

/// The children of an expression that are not its negation.
///
/// invariant: a negation that is a node of its own is left out. F# applies the function `not`,
/// so `not verbose` is an application of two children, of which one is tested.
fn operands<'tree>(document: &Document, expression: Node<'tree>) -> Vec<Node<'tree>> {
    code_children(expression)
        .into_iter()
        .filter(|child| {
            !document
                .language
                .negation_prefixes
                .contains(&document.parsed.text_of(*child).as_str())
        })
        .collect()
}

/// The text of what a branch condition tests, beneath any parentheses and negations around it.
///
/// decision: the condition is unwrapped node by node and not by deleting characters from its
/// text. A node with one child is stepped into while it adds only parentheses or a negation, so
/// `not(verbose)` tests `verbose` and the call `verbose()` does not: a call holds its callee
/// and its arguments, which is two children.
fn tested_name(document: &Document, condition: Node) -> String {
    let mut tested = condition;
    while let [inner] = operands(document, tested)[..] {
        let around = document.parsed.text_of(tested);
        let around = around.split_once(document.parsed.text_of(inner).as_str());
        if !around.is_some_and(|wrapping| only_wraps(wrapping, document.language.negation_prefixes))
        {
            break;
        }
        tested = inner;
    }
    js_trim(&document.parsed.text_of(tested)).to_owned()
}

/// Whether a parameter node declares `name`: the adapter's name for a typed parameter, which
/// reads a type written before the name too, as in `bool ready`; otherwise its text before any
/// type annotation or default, leaving out a `mut` or `&`. Matched by spelling, like the flag
/// itself.
fn declares(document: &Document, parameter: Node, name: &str) -> bool {
    if let Some(typed) = (document.language.typed_parameter)(parameter, document.parsed) {
        return typed.name == name;
    }
    let text = document.parsed.text_of(parameter);
    let declared = text.split([':', '=']).next().unwrap_or_default();
    declared
        .trim()
        .trim_start_matches(['&', '*'])
        .trim_start_matches("mut ")
        .trim()
        == name
}

/// The nodes of a body in which `name` still means the enclosing function's parameter: nested
/// function definitions are entered, except those that declare a parameter of that name.
fn nodes_seeing<'tree>(document: &Document, body: Node<'tree>, name: &str) -> Vec<Node<'tree>> {
    let mut nodes = Vec::new();
    let mut walker = walk(body);
    while let Some(step) = walker.next() {
        let Step::Enter(node) = step else { continue };
        let shadows = node != body
            && (document.language.is_function_definition)(node)
            && (document.language.callable_views)(node, document.parsed)
                .iter()
                .flat_map(|view| &view.parameters)
                .any(|parameter| declares(document, *parameter, name));
        if shadows {
            walker.skip_children();
        } else {
            nodes.push(node);
        }
    }
    nodes
}

/// A low finding when the signature's only positional boolean is tested directly by a branch in
/// the body.
///
/// decision: a boolean that is only stored, returned, or passed on is data, not a flag, and is
/// not reported. Two or more booleans are left to `boolean_blindness`.
/// tradeoff: the parameter is matched by spelling, so a shadowing local is mistaken for it and a
/// compound condition such as `verbose and ready` is not followed.
/// decision: where the language can force a boolean to be named, the message advises that
/// first: it is the smallest change that makes every call site say what it picks.
/// decision: a branch inside a nested function or a bound closure still counts, unless that
/// function declares a parameter of the flag's name. The flag is part of the outer function's
/// signature, and the closure is only where the branch is written; complexity is attributed to
/// the closure, but the parameter's interface stays the outer function's.
fn flag_argument(
    document: &Document,
    typed: &[TypedParameterNode],
    body: Node,
) -> Option<Violation> {
    let mut booleans = typed
        .iter()
        .filter(|parameter| parameter.is_positional_boolean());
    let (Some(flag), None) = (booleans.next(), booleans.next()) else {
        return None;
    };
    let branches_on_flag = nodes_seeing(document, body, &flag.name)
        .into_iter()
        .any(|node| {
            (document.language.branch_condition)(node)
                .is_some_and(|condition| tested_name(document, condition) == flag.name)
        });
    branches_on_flag.then(|| {
        let closed_set = document.language.closed_set_advice;
        let advice = if document.language.keyword_only_boundary_kinds.is_empty() {
            format!("two clearly named functions, or {closed_set} for the two modes")
        } else {
            format!("making it keyword-only (after a bare '*'), so every call names it; or use two clearly named functions, or {closed_set} for the two modes")
        };
        let message = format!(
            "Flag argument: boolean parameter '{}' selects between two code paths in this function, so a caller passing true or false says nothing at the call site about which path it picks. Consider {advice}.",
            flag.name
        );
        finding(document, flag.node, Severity::Low, message)
    })
}

/// Whether a function is defined inside another function and only ever handed to calls by name
/// there, so it has no call site of its own.
///
/// decision: such a callback is exempt from the swap-risk check only. Nobody writes its argument
/// list, so only the code that invokes it can swap its arguments. Where that code is the
/// project's own and the callback parameter states a function type, `callback_swap_risks` flags
/// that declaration; where it is a library, the library fixes the order and no wrapper type can
/// be applied. Its other findings stay.
/// invariant: the exemption needs every reference to the name in the enclosing function to be a
/// positional call argument, and at least one. A direct call, a return, an assignment or any
/// other use gives the function a call site or an escape of its own, and a caller of it can swap
/// its arguments. The binding that declares the name is not a reference: for a lambda or closure
/// it is the part of the definition's parent that comes before the definition, such as a `let`
/// pattern or a property's variable. A declared function names itself inside the definition, so
/// nothing before it in its block is skipped.
/// decision: this is read from syntax alone, at no cost of resolving callees.
/// tradeoff: a callee that merely stores the function, such as `callbacks.append(keep)`, still
/// exempts it, and a later call through the store is missed. References are matched by spelling
/// in the enclosing function's own nodes, so a shadowing variable of the same name counts as a
/// reference, and a use inside a deeper nested function is not seen.
fn is_callback(document: &Document, head: &FunctionHead) -> bool {
    let language = document.language;
    let definition = head.parameters_root;
    let Some((name, role)) = (language.callable_views)(definition, document.parsed)
        .into_iter()
        .find_map(|view| view.binding_name.map(|name| (name, view.role)))
    else {
        return false;
    };
    let mut ancestors = std::iter::successors(definition.parent(), |node| node.parent());
    let Some(enclosing) = ancestors.find(|node| (language.is_function_definition)(*node)) else {
        return false;
    };
    let is_declaring_binding = |node: Node| {
        role != CallableRole::NamedDefinition
            && node.end_byte() <= definition.start_byte()
            && definition
                .parent()
                .is_some_and(|binding| binding.start_byte() <= node.start_byte())
    };
    let mut references = own_nodes(document, enclosing)
        .into_iter()
        .filter(|node| {
            language.variable_reference_kinds.contains(&node.kind())
                && document.parsed.text_of(*node) == name
                && !is_declaring_binding(*node)
        })
        .peekable();
    references.peek().is_some()
        && references.all(|node| (language.is_positional_call_argument)(node))
}

/// The findings of one function head: swap risks, boolean blindness, a flag argument, then
/// stringly-typed control flow.
///
/// decision: a callback, as `is_callback` reads it, has no swap-risk finding.
fn head_findings(document: &Document, head: &FunctionHead) -> Vec<Violation> {
    let typed = head
        .parameters
        .map(|parameters| typed_parameters(document, parameters))
        .unwrap_or_default();
    let swaps = if is_callback(document, head) {
        Vec::new()
    } else {
        swap_risks(document, &typed)
    };
    swaps
        .into_iter()
        .chain(callback_swap_risks(document, &typed))
        .chain(boolean_blindness(document, &typed))
        .chain(flag_argument(document, &typed, head.body))
        .chain(stringly_typed_control_flow(document, head.body))
        .collect()
}

/// Report primitive obsession for every function head, nested definitions included, in source
/// order of the definitions.
///
/// decision: each logical head of a definition is analyzed on its own, so comparisons on a
/// same-named variable in two heads never add up to one finding.
pub fn primitive_obsession(document: &Document) -> Vec<Violation> {
    function_heads(document)
        .iter()
        .flat_map(|head| head_findings(document, head))
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{
        cpp_findings, csharp_findings, fsharp_findings, kotlin_findings, python_findings,
        rust_findings, typescript_findings,
    };
    use crate::options::Options;

    /// The findings as `(line, column, severity, start of the message)`.
    fn reported(source: &str) -> Vec<(usize, usize, Severity, String)> {
        python_findings(primitive_obsession, source, &Options::default())
            .into_iter()
            .map(|finding| {
                let kind = finding.message.split(':').next().unwrap().to_owned();
                (finding.line, finding.column, finding.severity, kind)
            })
            .collect()
    }

    fn messages(source: &str) -> Vec<String> {
        python_findings(primitive_obsession, source, &Options::default())
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn the_boolean_messages_advise_the_closed_type_of_the_language() {
        let found = |source: &str| -> String {
            rust_findings(primitive_obsession, source, &Options::default())[0]
                .message
                .clone()
        };

        assert!(found("fn f(a: bool, b: bool) {}\n").ends_with(
            "Consider an enum for the valid combinations instead of independent booleans."
        ));
        assert!(
            found("fn f(verbose: bool) {\n    if verbose { g(); } else { h(); }\n}\n")
                .ends_with("Consider two clearly named functions, or an enum for the two modes.")
        );
    }

    #[test]
    fn the_boolean_blindness_message_advises_keyword_only_parameters_where_the_language_has_them() {
        let source = "def f(a: bool, b: bool):\n    pass\n";

        assert!(
            messages(source)[0].contains("Consider making them keyword-only (after a bare '*')")
        );
    }

    #[test]
    fn the_flag_message_advises_a_keyword_only_parameter_where_the_language_has_one() {
        let source =
            "def f(verbose: bool):\n    if verbose:\n        g()\n    else:\n        h()\n";

        assert!(messages(source)[0].contains("Consider making it keyword-only (after a bare '*')"));
    }

    #[test]
    fn the_stringly_typed_message_advises_the_closed_type_of_the_language() {
        let source = "fn f(kind: &str) -> u8 {\n    if kind == \"a\" { 1 } else if kind == \"b\" { 2 } else if kind == \"c\" { 3 } else { 0 }\n}\n";
        let found = rust_findings(primitive_obsession, source, &Options::default());
        let advice: Vec<&str> = found
            .iter()
            .filter_map(|finding| finding.message.split(". Consider ").nth(1))
            .collect();
        assert_eq!(
            advice,
            ["an enum to catch typos and get exhaustiveness checking."]
        );
    }

    #[test]
    fn a_borrowed_boolean_is_a_boolean_and_not_a_swap_risk() {
        let kinds = |source: &str| -> Vec<String> {
            rust_findings(primitive_obsession, source, &Options::default())
                .into_iter()
                .map(|finding| finding.message.split(':').next().unwrap().to_owned())
                .collect()
        };

        assert_eq!(kinds("fn f(a: &bool, b: &bool) {}"), ["Boolean blindness"]);
        assert_eq!(
            kinds("fn f(a: &bool, n: u8, b: bool) {}"),
            ["Boolean blindness"]
        );
        assert_eq!(kinds("fn f(a: &str, b: &str) {}"), ["Primitive obsession"]);
    }

    #[test]
    fn an_extension_receiver_is_in_no_pair_and_is_no_positional_boolean() {
        let lines = |members: &str| -> Vec<usize> {
            let source = format!("static class C {{\n{members}\n}}");
            csharp_findings(primitive_obsession, &source, &Options::default())
                .into_iter()
                .map(|finding| finding.line)
                .collect()
        };

        assert_eq!(
            lines("static string F(this string text, string suffix) => text;"),
            Vec::<usize>::new()
        );
        assert_eq!(
            lines("static string F(this string text, string a, string b) => text;"),
            [1]
        );
        assert_eq!(
            lines("static bool F(this bool on, bool forced) => on;"),
            Vec::<usize>::new()
        );
        assert_eq!(
            lines("static string F(string text, string suffix) => text;"),
            [1]
        );
    }

    #[test]
    fn adjacent_parameters_of_one_primitive_type_are_a_swap_risk() {
        let found = messages("def pay(amount: int, fee: int, note: str):\n    pass\n");
        assert_eq!(
            found,
            [
                "Primitive obsession: consecutive parameters 'amount: int' and 'fee: int' share the same primitive type — a caller can swap them and nothing will complain. Consider making both keyword-only (after a bare '*'), so every call names them; or NewType or a dataclass so the type checker catches it."
            ]
        );
    }

    #[test]
    fn the_swap_message_leaves_out_keyword_only_where_the_language_has_none() {
        let found = rust_findings(
            primitive_obsession,
            "fn pay(amount: u64, fee: u64) {}\n",
            &Options::default(),
        );
        assert!(found[0].message.ends_with(
            "nothing will complain. Consider a newtype struct or enum so the type checker catches it."
        ));
    }

    #[test]
    fn a_parameter_typed_as_a_callback_with_adjacent_primitives_is_a_swap_risk() {
        let found = messages(
            "def keep(items: list[int], predicate: Callable[[int, int], bool]):\n    pass\n",
        );
        assert_eq!(
            found,
            [
                "Primitive obsession: callback 'predicate: Callable[[int, int], bool]' takes consecutive 'int' parameters — every callback passed here can swap them and nothing will complain. Consider NewType or a dataclass for the callback's parameters so the type checker catches it."
            ]
        );
        for clean in [
            "def f(p: Callable[[int, str], bool]):\n    pass\n",
            "def f(p: Callable[[bool, bool], bool]):\n    pass\n",
            "def f(p: Callable[[Money, Money], bool]):\n    pass\n",
            "def f(p: Callable[..., bool]):\n    pass\n",
        ] {
            assert!(messages(clean).is_empty(), "{clean}");
        }
    }

    #[test]
    fn a_borrowed_primitive_is_still_a_primitive() {
        let found = |parameters: &str| {
            let source = format!("fn f({parameters}) {{}}\n");
            rust_findings(primitive_obsession, &source, &Options::default()).len()
        };
        assert_eq!(found("a: &str, b: &str"), 1);
        assert_eq!(found("a: &mut String, b: &mut String"), 1);
        assert_eq!(found("a: &'a u8, b: &'a u8"), 1);
        assert_eq!(found("a: String, b: String"), 1);
        assert_eq!(found("a: &str, b: String"), 0, "two different types");
        assert_eq!(found("a: &Path, b: &Path"), 0, "not a primitive");
    }

    #[test]
    fn untyped_parameters_do_not_separate_and_domain_types_are_not_primitive() {
        assert_eq!(
            reported("def f(a: int, x, b: int = 2):\n    pass\n").len(),
            1
        );
        assert!(reported("def f(a: Money, b: Money, c: int, d: str):\n    pass\n").is_empty());
    }

    #[test]
    fn a_pair_is_exempt_only_when_both_are_keyword_only() {
        assert!(reported("def f(*, a: int, b: int):\n    pass\n").is_empty());
        assert!(reported("def f(*args, a: int, b: int):\n    pass\n").is_empty());
        assert_eq!(reported("def f(a: int, *, b: int):\n    pass\n").len(), 1);
    }

    #[test]
    fn two_positional_booleans_are_blind_wherever_they_stand() {
        let found =
            messages("def f(a: bool, name: str, b: bool, c: bool, *, d: bool):\n    pass\n");
        assert_eq!(
            found,
            [
                "Boolean blindness: this signature takes 3 boolean parameters (a, b, c), adjacent or not — a call site like f(true, false, ...) doesn't say which flag is which, and combinations invalid in this domain still type-check. Consider making them keyword-only (after a bare '*'), so every call names them; or an Enum or Literal type for the valid combinations instead of independent booleans."
            ]
        );
        assert!(
            messages("def f(a: bool, b: bool):\n    pass\n")[0].contains("f(true, false) doesn't")
        );
    }

    #[test]
    fn a_lone_boolean_is_a_flag_only_when_a_branch_tests_it() {
        let flagged = "def f(verbose: bool):\n    if not (verbose):\n        quiet()\n";
        let ternary = "def f(verbose: bool):\n    return a if verbose else b\n";
        let stored = "def f(visible: bool):\n    self.visible = visible\n";
        let compound = "def f(verbose: bool, ready):\n    if verbose and ready:\n        go()\n";

        assert_eq!(
            reported(flagged),
            [(0, 6, Severity::Low, "Flag argument".to_owned())]
        );
        assert_eq!(reported(ternary).len(), 1);
        assert!(reported(stored).is_empty());
        assert!(reported(compound).is_empty());
        assert!(
            messages(flagged)[0].starts_with("Flag argument: boolean parameter 'verbose' selects")
        );
    }

    #[test]
    fn a_flag_is_read_through_parentheses_and_negation_and_a_call_of_its_name_is_not_a_test() {
        let tight = "def f(verbose: bool):\n    if not(verbose):\n        quiet()\n";
        let nested = "def f(verbose: bool):\n    if (not (verbose)):\n        quiet()\n";
        let called = "def f(verbose: bool):\n    if verbose():\n        quiet()\n";
        let called_negated = "def f(verbose: bool):\n    if not verbose(1):\n        quiet()\n";

        assert_eq!(reported(tight).len(), 1);
        assert_eq!(reported(nested).len(), 1);
        assert!(reported(called).is_empty());
        assert!(reported(called_negated).is_empty());
    }

    #[test]
    fn three_distinct_strings_compared_with_one_name_are_stringly_typed() {
        let source = "def f(kind, other):\n    if kind == \"b\":\n        pass\n    elif \"a\" == kind:\n        pass\n    elif kind in (\"c\", \"d\", \"e\"):\n        pass\n    if other == \"x\" or other == \"y\" or other != \"z\":\n        pass\n";
        let found = python_findings(primitive_obsession, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (1, 7, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Stringly-typed control flow: 'kind' is compared against 5 distinct string literals (a, b, c, d, …). Consider an Enum or Literal type to catch typos and get exhaustiveness checking."
        );
    }

    #[test]
    fn a_nested_function_passed_to_a_call_by_name_is_no_swap_risk() {
        let callback = "def outer(items):\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    return apply(items, keep)\n";
        assert!(reported(callback).is_empty());

        let stored = "def outer():\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    return keep\n";
        assert_eq!(
            reported(stored).len(),
            1,
            "returning it is not handing it to a callee"
        );

        let top_level = "def keep(x: int, index: int) -> bool:\n    return index > 0\n\n\ndef outer(items):\n    return apply(items, keep)\n";
        assert_eq!(
            reported(top_level).len(),
            1,
            "a public function has callers of its own"
        );

        let flag = "def outer(items):\n    def keep(a: bool, b: bool) -> bool:\n        return a\n    return apply(items, keep)\n";
        assert_eq!(reported(flag).len(), 1, "the other findings stay");

        let called = "def outer(items):\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    keep(1, 2)\n    return apply(items, keep)\n";
        assert_eq!(
            reported(called).len(),
            1,
            "a direct call is a call site of its own"
        );

        let escaped = "def outer(items):\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    apply(items, keep)\n    return keep\n";
        assert_eq!(
            reported(escaped).len(),
            1,
            "a function that is also returned has callers"
        );

        let escaped_first = "def outer(items):\n    held = keep\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    return apply(items, keep)\n";
        assert_eq!(
            reported(escaped_first).len(),
            1,
            "a use before the definition is a reference too"
        );

        let unused = "def outer():\n    def keep(x: int, index: int) -> bool:\n        return index > 0\n    return 1\n";
        assert_eq!(reported(unused).len(), 1, "never passed is not a callback");
    }

    #[test]
    fn a_typescript_nested_function_only_passed_to_a_call_is_no_swap_risk() {
        let count = |source: &str| {
            typescript_findings(primitive_obsession, source, &Options::default()).len()
        };
        let body = "  function keep(x: number, index: number) { return index > 0; }\n";
        let wrap = |rest: &str| format!("function outer(items: number[]) {{\n{body}{rest}}}\n");
        assert_eq!(count(&wrap("  return apply(items, keep);\n")), 0);
        assert_eq!(
            count(&wrap("  keep(1, 2);\n  return apply(items, keep);\n")),
            1
        );
        assert_eq!(count(&wrap("  apply(items, keep);\n  return keep;\n")), 1);
        assert_eq!(count(&wrap("  return 1;\n")), 1, "never passed");
    }

    #[test]
    fn a_typescript_arrow_bound_to_a_variable_is_a_function_of_its_own() {
        let count = |source: &str| {
            typescript_findings(primitive_obsession, source, &Options::default()).len()
        };
        let arrow = "const keep = (x: number, index: number) => index > 0;\n";
        assert_eq!(count(arrow), 1, "a module-level const arrow");

        let nested = "function outer(items: number[]) {\n  const keep = (x: number, index: number) => index > 0;\n  return keep(1, 2);\n}\n";
        assert_eq!(count(nested), 1, "a const arrow in a function, called");

        let callback = "function outer(items: number[]) {\n  const keep = (x: number, index: number) => index > 0;\n  return apply(items, keep);\n}\n";
        assert_eq!(count(callback), 0, "a const arrow only passed to a call");

        let expression =
            "const keep = function (x: number, index: number) { return index > 0; };\n";
        assert_eq!(
            count(expression),
            1,
            "a function expression is bound the same way"
        );

        let inline = "apply(items, (x: number, index: number) => index > 0);\n";
        assert_eq!(count(inline), 0, "an unbound arrow is inline");

        let bare = "const f = x => [1].map((a: number, b: number) => a + b);\n";
        assert_eq!(
            count(bare),
            0,
            "a bare parameter does not borrow a nested list"
        );
    }

    #[test]
    fn a_rust_closure_bound_to_a_name_is_a_function_of_its_own() {
        let count =
            |source: &str| rust_findings(primitive_obsession, source, &Options::default()).len();
        let bound =
            "fn outer() {\n    let keep = |x: i32, index: i32| index > 0;\n    keep(1, 2);\n}\n";
        assert_eq!(count(bound), 1, "a let-bound closure, called");

        let item = "const KEEP: fn(i32, i32) -> bool = |x: i32, index: i32| index > 0;\n";
        assert_eq!(count(item), 1, "a const-bound closure");

        let passed = "fn outer(items: Vec<i32>) {\n    let keep = |x: i32, index: i32| index > 0;\n    apply(items, keep);\n}\n";
        assert_eq!(count(passed), 0, "only passed to a call");

        let inline =
            "fn outer(items: Vec<i32>) {\n    apply(items, |x: i32, index: i32| index > 0);\n}\n";
        assert_eq!(count(inline), 0, "an unbound closure is inline");

        let untyped = "fn outer() {\n    let keep = |x, index| index > 0;\n    keep(1, 2);\n}\n";
        assert_eq!(count(untyped), 0, "no stated types, no pair");
    }

    #[test]
    fn a_flag_tested_only_in_a_bound_closure_is_still_the_outer_functions_flag() {
        let count =
            |source: &str| rust_findings(primitive_obsession, source, &Options::default()).len();
        let captured =
            "fn f(ready: bool) {\n    let go = || if ready { a() } else { b() };\n    go();\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let nested = "fn f(ready: bool) {\n    let go = move || {\n        let again = || if ready { a() } else { b() };\n        again();\n    };\n    go();\n}\n";
        assert_eq!(count(nested), 1, "a closure in a closure");

        let shadowed = "fn f(ready: bool) {\n    let go = |ready| if ready { a() } else { b() };\n    go(true);\n}\n";
        assert_eq!(
            count(shadowed),
            0,
            "the closure's own parameter, not the flag"
        );
    }

    #[test]
    fn a_typescript_flag_tested_only_in_a_bound_arrow_is_the_outer_functions_flag() {
        let count = |source: &str| {
            typescript_findings(primitive_obsession, source, &Options::default()).len()
        };
        let captured = "function f(ready: boolean) {\n  const go = () => { if (ready) { a(); } else { b(); } };\n  go();\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "function f(ready: boolean) {\n  const go = (ready) => { if (ready) { a(); } };\n  go(true);\n}\n";
        assert_eq!(count(shadowed), 0, "the arrow's own parameter");
    }

    #[test]
    fn a_rust_static_closure_is_a_function_of_its_own() {
        let count =
            |source: &str| rust_findings(primitive_obsession, source, &Options::default()).len();
        let item = "static KEEP: fn(i32, i32) -> bool = |x: i32, index: i32| index > 0;\n";
        assert_eq!(count(item), 1);
    }

    #[test]
    fn a_kotlin_lambda_bound_to_a_val_is_a_function_of_its_own() {
        let count =
            |source: &str| kotlin_findings(primitive_obsession, source, &Options::default()).len();
        let called = "fun outer() {\n    val keep = { x: Int, index: Int -> index > 0 }\n    keep(1, 2)\n}\n";
        assert_eq!(count(called), 1, "a local val lambda, called");

        let top = "val keep = { x: Int, index: Int -> index > 0 }\n";
        assert_eq!(count(top), 1, "a file-level val lambda");

        let member = "class C {\n    val keep = { x: Int, index: Int -> index > 0 }\n}\n";
        assert_eq!(count(member), 1, "a class member lambda");

        let passed = "fun outer(items: List<Int>) {\n    val keep = { x: Int, index: Int -> index > 0 }\n    apply(items, keep)\n}\n";
        assert_eq!(count(passed), 0, "only passed to a call");

        let inline = "fun outer(items: List<Int>) {\n    apply(items, { x: Int, index: Int -> index > 0 })\n}\n";
        assert_eq!(count(inline), 0, "an unbound lambda is inline");

        let untyped =
            "fun outer() {\n    val keep = { x, index -> index > 0 }\n    keep(1, 2)\n}\n";
        assert_eq!(count(untyped), 0, "no stated types, no pair");

        let none = "fun outer() {\n    val go = { println(1) }\n    fun inner(a: Int, b: Int) {}\n    inner(1, 2)\n    go()\n}\n";
        assert_eq!(
            count(none),
            1,
            "a lambda without parameters borrows no nested list"
        );
    }

    #[test]
    fn a_kotlin_function_with_modifiers_keeps_its_own_parameter_list() {
        let count =
            |source: &str| kotlin_findings(primitive_obsession, source, &Options::default()).len();
        let modified = "private inline fun keep(x: Int, index: Int): Boolean = index > 0\n";
        assert_eq!(count(modified), 1, "modifiers do not hide the parameters");
    }

    #[test]
    fn a_kotlin_anonymous_function_bound_to_a_val_is_a_function_of_its_own() {
        let count =
            |source: &str| kotlin_findings(primitive_obsession, source, &Options::default()).len();
        let keep = "    val keep = fun(x: Int, index: Int): Boolean = index > 0\n";
        let wrap = |rest: &str| format!("fun outer(items: List<Int>) {{\n{keep}{rest}}}\n");
        assert_eq!(count(&wrap("    keep(1, 2)\n")), 1, "a local, called");
        assert_eq!(count(&wrap("    apply(items, keep)\n")), 0, "only passed");
        assert_eq!(
            count(&wrap("    apply(items, keep)\n    val held = keep\n")),
            1,
            "also stored"
        );

        let block = "fun outer() {\n    val keep = fun(x: Int, index: Int): Boolean { return index > 0 }\n    keep(1, 2)\n}\n";
        assert_eq!(count(block), 1, "a block body");

        let annotated = "fun outer() {\n    val keep: (Int, Int) -> Boolean = fun(x: Int, index: Int) = index > 0\n    keep(1, 2)\n}\n";
        assert_eq!(count(annotated), 1, "an annotated val");

        let inline = "fun outer(items: List<Int>) {\n    apply(items, fun(x: Int, index: Int) = index > 0)\n}\n";
        assert_eq!(count(inline), 0, "an unbound anonymous function is inline");

        let untyped =
            "fun outer() {\n    val keep = fun(x, index) = index > 0\n    keep(1, 2)\n}\n";
        assert_eq!(count(untyped), 0, "no stated types, no pair");

        let none = "fun outer() {\n    val go = fun() = 1\n    fun inner(a: Int, b: Int) {}\n    inner(1, 2)\n    go()\n}\n";
        assert_eq!(count(none), 1, "no parameters borrows no nested list");

        assert_eq!(
            count("val keep = fun(x: Int, index: Int) = index > 0\n"),
            1,
            "a file-level val"
        );
        assert_eq!(
            count("class C {\n    val keep = fun(x: Int, index: Int) = index > 0\n}\n"),
            1,
            "a class member"
        );
    }

    #[test]
    fn a_kotlin_flag_tested_only_in_a_bound_anonymous_function_is_the_outer_functions_flag() {
        let count =
            |source: &str| kotlin_findings(primitive_obsession, source, &Options::default()).len();
        let captured = "fun f(ready: Boolean) {\n    val go = fun() { if (ready) a() else b() }\n    go()\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "fun f(ready: Boolean) {\n    val go = fun(ready: Boolean) { if (ready) a() else b() }\n    go(true)\n}\n";
        assert_eq!(
            count(shadowed),
            1,
            "the function's own flag, not the outer one's"
        );
    }

    #[test]
    fn a_kotlin_flag_tested_only_in_a_bound_lambda_is_the_outer_functions_flag() {
        let count =
            |source: &str| kotlin_findings(primitive_obsession, source, &Options::default()).len();
        let captured =
            "fun f(ready: Boolean) {\n    val go = { if (ready) a() else b() }\n    go()\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "fun f(ready: Boolean) {\n    val go = { ready -> if (ready) a() else b() }\n    go(true)\n}\n";
        assert_eq!(
            count(shadowed),
            0,
            "the lambda's own parameter, not the flag"
        );
    }

    #[test]
    fn a_csharp_lambda_bound_to_a_variable_is_a_function_of_its_own() {
        let count =
            |source: &str| csharp_findings(primitive_obsession, source, &Options::default()).len();
        let wrap =
            |body: &str| format!("class C {{\n    void M(int[] items) {{\n{body}    }}\n}}\n");
        let keep = "        System.Func<int, int, bool> keep = (int x, int index) => index > 0;\n";
        assert_eq!(
            count(&wrap(&format!("{keep}        keep(1, 2);\n"))),
            1,
            "a local, called"
        );
        assert_eq!(
            count(&wrap(&format!("{keep}        Apply(items, keep);\n"))),
            0,
            "only passed"
        );
        assert_eq!(
            count(&wrap(&format!(
                "{keep}        Apply(items, keep);\n        var held = keep;\n"
            ))),
            1,
            "also stored"
        );
        assert_eq!(
            count(&wrap(
                "        Apply(items, (int x, int index) => index > 0);\n"
            )),
            0,
            "inline"
        );
        assert_eq!(
            count(&wrap(
                "        var keep = (int x, int index) => index > 0;\n        keep(1, 2);\n"
            )),
            1,
            "var-bound"
        );
        assert_eq!(
            count(&wrap(
                "        var keep = delegate (int x, int index) { return index > 0; };\n        keep(1, 2);\n"
            )),
            1,
            "an anonymous method"
        );
        assert_eq!(
            count(&wrap(
                "        System.Func<int, int, bool> keep = (x, index) => index > 0;\n        keep(1, 2);\n"
            )),
            0,
            "untyped parameters"
        );
        assert_eq!(
            count(&wrap(
                "        System.Func<int, int> keep = x => x;\n        keep(1);\n"
            )),
            0,
            "a bare parameter"
        );

        let field = "class C {\n    System.Func<int, int, bool> Keep = (int x, int index) => index > 0;\n}\n";
        assert_eq!(count(field), 1, "a field");
    }

    #[test]
    fn a_csharp_lambda_with_no_parameter_list_borrows_no_nested_one() {
        let count =
            |source: &str| csharp_findings(primitive_obsession, source, &Options::default()).len();
        let source = "class C {\n    void M() {\n        System.Action go = () => { };\n        void Inner(int a, int b) { }\n        Inner(1, 2);\n    }\n}\n";
        assert_eq!(count(source), 1, "only the local function");
    }

    #[test]
    fn a_csharp_flag_tested_only_in_a_bound_lambda_is_the_outer_methods_flag() {
        let count =
            |source: &str| csharp_findings(primitive_obsession, source, &Options::default()).len();
        let captured = "class C {\n    void M(bool ready) {\n        System.Action go = () => { if (ready) A(); else B(); };\n        go();\n    }\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "class C {\n    void M(bool ready) {\n        System.Action<bool> go = (ready) => { if (ready) A(); else B(); };\n        go(true);\n    }\n}\n";
        assert_eq!(
            count(shadowed),
            0,
            "the lambda's own parameter, not the flag"
        );

        let typed = "class C {\n    void M(bool ready) {\n        System.Action<bool> go = (bool ready) => { if (ready) A(); else B(); };\n        go(true);\n    }\n}\n";
        assert_eq!(
            count(typed),
            1,
            "a typed shadowing parameter is the lambda's own flag, not the outer one's"
        );
    }

    #[test]
    fn every_csharp_definition_kind_keeps_its_parameter_list() {
        let count =
            |source: &str| csharp_findings(primitive_obsession, source, &Options::default()).len();
        assert_eq!(
            count("class C { void M(int a, int b) { } }\n"),
            1,
            "a method"
        );
        assert_eq!(
            count("class C { C(int a, int b) { } }\n"),
            1,
            "a constructor"
        );
        assert_eq!(
            count("class C { void M() { void Local(int a, int b) { } Local(1, 2); } }\n"),
            1,
            "a local function"
        );
        assert_eq!(
            count("class C { public static C operator +(C a, C b) => a; }\n"),
            0,
            "an operator is no definition here, and its parameters are not primitives"
        );
    }

    #[test]
    fn a_csharp_lambda_is_bound_only_by_a_direct_initializer() {
        let count =
            |source: &str| csharp_findings(primitive_obsession, source, &Options::default()).len();
        let direct = "class C { void M() { System.Func<int, int, bool> f = (int a, int b) => a > b; f(1, 2); } }\n";
        assert_eq!(count(direct), 1);

        let wrapped = "class C { void M() { System.Func<int, int, bool> f = ((int a, int b) => a > b); f(1, 2); } }\n";
        assert_eq!(
            count(wrapped),
            0,
            "parentheses make it inline: a known limit"
        );
    }

    #[test]
    fn a_cpp_lambda_bound_to_a_variable_is_a_function_of_its_own() {
        let count =
            |source: &str| cpp_findings(primitive_obsession, source, &Options::default()).len();
        let wrap = |body: &str| format!("void outer(Items items) {{\n{body}}}\n");
        let keep = "    auto keep = [](int x, int index) { return index > 0; };\n";
        assert_eq!(
            count(&wrap(&format!("{keep}    keep(1, 2);\n"))),
            1,
            "a local, called"
        );
        assert_eq!(
            count(&wrap(&format!("{keep}    apply(items, keep);\n"))),
            0,
            "only passed"
        );
        assert_eq!(
            count(&wrap(&format!(
                "{keep}    apply(items, keep);\n    auto held = keep;\n"
            ))),
            1,
            "also stored"
        );
        assert_eq!(
            count(&wrap(
                "    apply(items, [](int x, int index) { return index > 0; });\n"
            )),
            0,
            "inline"
        );
        assert_eq!(
            count(&wrap(
                "    std::function<bool(int, int)> keep = [&](int x, int index) { return index > 0; };\n    keep(1, 2);\n"
            )),
            1,
            "a captured, typed std::function"
        );
        assert_eq!(
            count(&wrap(
                "    auto keep = [](int x, int index) mutable -> bool { return index > 0; };\n    keep(1, 2);\n"
            )),
            1,
            "a trailing return type"
        );
        assert_eq!(
            count(&wrap(
                "    auto keep = [](auto x, auto y) { return x; };\n    keep(1, 2);\n"
            )),
            0,
            "generic parameters"
        );
        assert_eq!(
            count(&wrap(
                "    auto go = [] { return 1; };\n    void inner(int a, int b);\n    go();\n"
            )),
            0,
            "no parameter list borrows no nested one"
        );

        let top = "auto keep = [](int x, int index) { return index > 0; };\n";
        assert_eq!(count(top), 1, "a file-level variable");
        let field = "struct S {\n    std::function<bool(int, int)> keep = [](int x, int index) { return index > 0; };\n};\n";
        assert_eq!(count(field), 1, "a class field");
    }

    #[test]
    fn a_cpp_flag_tested_only_in_a_bound_lambda_is_the_outer_functions_flag() {
        let count =
            |source: &str| cpp_findings(primitive_obsession, source, &Options::default()).len();
        let captured = "void f(bool ready) {\n    auto go = [&] { if (ready) a(); else b(); };\n    go();\n}\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "void f(bool ready) {\n    auto go = [](bool ready) { if (ready) a(); else b(); };\n    go(true);\n}\n";
        assert_eq!(
            count(shadowed),
            1,
            "the lambda's own flag is its finding, not the outer one's"
        );
    }

    #[test]
    fn a_typed_shadowing_parameter_is_the_nested_functions_flag_in_every_language() {
        let options = Options::default();
        // Each nested function declares its own `ready` and tests it: that is the nested
        // function's flag, and the outer function's `ready` is not tested anywhere.
        let own = |found: Vec<crate::detectors::test_support::Reported>| found.len();
        assert_eq!(
            own(python_findings(
                primitive_obsession,
                "def f(ready: bool):\n    def go(ready: bool):\n        if ready:\n            a()\n        else:\n            b()\n    go(True)\n",
                &options
            )),
            1,
            "python"
        );
        assert_eq!(
            own(rust_findings(
                primitive_obsession,
                "fn f(ready: bool) {\n    let go = |ready: bool| if ready { a() } else { b() };\n    go(true);\n}\n",
                &options
            )),
            1,
            "rust typed"
        );
        assert_eq!(
            own(rust_findings(
                primitive_obsession,
                "fn f(ready: bool) {\n    let go = |mut ready: bool| if ready { a() } else { b() };\n    go(true);\n}\n",
                &options
            )),
            1,
            "rust `mut`: the closure's own flag, and the outer `ready` is shadowed"
        );
        assert_eq!(
            own(kotlin_findings(
                primitive_obsession,
                "fun f(ready: Boolean) {\n    val go = { ready: Boolean -> if (ready) a() else b() }\n    go(true)\n}\n",
                &options
            )),
            1,
            "kotlin"
        );
        assert_eq!(
            own(typescript_findings(
                primitive_obsession,
                "function f(ready: boolean) {\n  const go = (ready: boolean) => { if (ready) { a(); } else { b(); } };\n  go(true);\n}\n",
                &options
            )),
            1,
            "typescript"
        );
    }

    #[test]
    fn an_fsharp_function_expression_bound_by_let_is_a_function_of_its_own() {
        let count =
            |source: &str| fsharp_findings(primitive_obsession, source, &Options::default()).len();
        let wrap = |body: &str| format!("module M\n\nlet outer items =\n{body}");
        let keep = "    let keep = fun (x: int) (index: int) -> index > 0\n";
        assert_eq!(
            count(&wrap(&format!("{keep}    keep 1 2\n"))),
            1,
            "a local, called"
        );
        assert_eq!(
            count(&wrap(&format!("{keep}    apply items keep\n"))),
            0,
            "only passed"
        );
        assert_eq!(
            count(&wrap(&format!(
                "{keep}    let held = keep\n    apply items keep\n"
            ))),
            1,
            "also stored"
        );
        assert_eq!(
            count(&wrap(
                "    apply items (fun (x: int) (index: int) -> index > 0)\n"
            )),
            0,
            "inline"
        );
        assert_eq!(
            count(&wrap(
                "    let keep = fun x index -> index > 0\n    keep 1 2\n"
            )),
            0,
            "untyped parameters"
        );
        assert_eq!(
            count(&wrap(
                "    let go = fun () -> 1\n    let inner (a: int) (b: int) = a\n    go ()\n"
            )),
            1,
            "no argument list borrows no nested one"
        );
        assert_eq!(
            count("module M\n\nlet keep = fun (x: int) (index: int) -> index > 0\n"),
            1,
            "a file-level let"
        );
        assert_eq!(
            count(
                "module M\n\ntype T() =\n    member this.Keep = fun (x: int) (index: int) -> index > 0\n"
            ),
            1,
            "a member"
        );
    }

    #[test]
    fn an_fsharp_function_expression_is_bound_only_as_the_value_of_a_value_binding() {
        let count =
            |source: &str| fsharp_findings(primitive_obsession, source, &Options::default()).len();
        assert_eq!(
            count("module M\n\nlet f (a: string) = fun (x: int) (y: int) -> x\n"),
            0,
            "a fun returned by a function is inline"
        );
        assert_eq!(
            count(
                "module M\n\ntype T() =\n    member this.M(a: string) = fun (x: int) (y: int) -> x\n"
            ),
            0,
            "a fun returned by a method is inline"
        );
        assert_eq!(
            count("module M\n\nlet go : int -> int -> int = fun (x: int) (y: int) -> x\n"),
            1,
            "an annotated binding"
        );
        assert_eq!(
            count(
                "module M\n\nlet rec isEven = fun (n: int) (m: int) -> n\nand isOdd = fun (a: int) (b: int) -> a\n"
            ),
            2,
            "every binding of a recursive group, not only the first"
        );
    }

    #[test]
    fn an_fsharp_flag_tested_only_in_a_bound_function_expression_is_the_outer_functions_flag() {
        let count =
            |source: &str| fsharp_findings(primitive_obsession, source, &Options::default()).len();
        let captured = "module M\n\nlet f (ready: bool) =\n    let go = fun () -> if ready then a () else b ()\n    go ()\n";
        assert_eq!(count(captured), 1, "a captured flag");

        let shadowed = "module M\n\nlet f (ready: bool) =\n    let go = fun (ready: bool) -> if ready then a () else b ()\n    go true\n";
        assert_eq!(
            count(shadowed),
            1,
            "the lambda's own flag is its finding, not the outer one's"
        );
    }

    #[test]
    fn a_nested_function_is_read_once_and_not_as_part_of_its_outer_function() {
        let comparisons = "def outer():\n    def inner(kind):\n        if kind == \"a\" or kind == \"b\" or kind == \"c\":\n            pass\n    return inner\n";
        assert_eq!(
            reported(comparisons),
            [(
                2,
                11,
                Severity::Low,
                "Stringly-typed control flow".to_owned()
            )]
        );

        let outer_flag = "def outer(verbose: bool):\n    def inner(verbose):\n        if verbose:\n            pass\n    return inner\n";
        assert!(reported(outer_flag).is_empty());

        let callback = "def outer(verbose: bool):\n    return lambda: 1 if verbose else 2\n";
        assert_eq!(
            reported(callback).len(),
            1,
            "a lambda is part of its function"
        );
    }

    #[test]
    fn findings_come_per_function_parameters_first_then_names_in_order() {
        let source = "def f(a: int, b: int):\n    if zed == \"1\" or zed == \"2\" or zed == \"3\":\n        pass\n    if abe == \"1\" or abe == \"2\" or abe == \"3\":\n        pass\n";
        let kinds: Vec<String> = messages(source)
            .into_iter()
            .map(|message| message.chars().take(34).collect())
            .collect();
        assert_eq!(
            kinds,
            [
                "Primitive obsession: consecutive p",
                "Stringly-typed control flow: 'abe'",
                "Stringly-typed control flow: 'zed'"
            ]
        );
    }

    #[test]
    fn a_boolean_type_and_a_negation_are_spelled_by_the_language_of_the_file() {
        use crate::languages::adapter_for;
        use esa_grammars::Grammar;

        let spelled = |grammar: Grammar| {
            let adapter = adapter_for(grammar);
            (adapter.boolean_type_names, adapter.negation_prefixes)
        };
        assert_eq!(spelled(Grammar::Python), (&["bool"][..], &["not"][..]));
        assert_eq!(spelled(Grammar::Rust), (&["bool"][..], &["!"][..]));
        assert_eq!(spelled(Grammar::Cpp), (&["bool"][..], &["!", "not"][..]));
    }
}
