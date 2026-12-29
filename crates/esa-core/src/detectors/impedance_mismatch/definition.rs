//! Which function of the document a call calls, for the impedance mismatch rule, where the
//! document defines several of one name.
//!
//! Reading path: `definitions_by_name` (the functions of the document) → `called_definition` (the
//! one a call calls, when the document proves it) → `Definition::accepts` (whether a function
//! takes the number of arguments a call passes).

use std::collections::BTreeMap;

use esa_grammars::{Node, NodeKind};

use super::callee::Callee;
use crate::analyze::Document;
use crate::detectors::callables::{callables, has_callable_view};
use crate::languages::{CallSite, CallableRole, CallableView};
use crate::traversal::{Step, children, walk};

/// One function the document defines or binds to a name.
pub(super) struct Definition<'tree> {
    pub(super) anchor: Node<'tree>,
    /// The type the function is defined in; `None` outside every type.
    pub(super) own_type: Option<usize>,
    /// The named module the function is defined in, where the language has them inside a file;
    /// `None` outside every one.
    module: Option<usize>,
    /// The function the definition is nested in, which alone can call it by name; `None` for a
    /// member of a module or a type.
    nested_in: Option<usize>,
    /// How many arguments a call must pass, the receiver included where the function lists it;
    /// `None` when calls may pass different numbers, or the parameters do not say.
    arity: Option<usize>,
    /// Whether the function lists the object it works on as its first parameter, as a Python
    /// method lists `self`.
    lists_receiver: bool,
}

impl Definition<'_> {
    /// Whether a call that passes this many arguments can be a call of the function. A number
    /// that is not known, on either side, rules nothing out.
    fn accepts(&self, passed: Option<usize>, on_own_object: bool) -> bool {
        let receiver = usize::from(on_own_object && self.lists_receiver);
        match (self.arity, passed) {
            (Some(arity), Some(passed)) => arity == passed + receiver,
            _ => true,
        }
    }
}

/// The nodes around a node, the innermost first.
fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(node.parent(), Node::parent)
}

/// The types a node is written in, the innermost first: classes, or what the language has for
/// them.
pub(super) fn enclosing_types(node: Node, document: &Document) -> impl Iterator<Item = usize> {
    ancestors(node)
        .filter(|ancestor| (document.language.is_class_definition)(*ancestor))
        .map(|ancestor| ancestor.id())
}

/// The innermost named module a node is written in, where the language has them inside a file.
pub(super) fn enclosing_module(node: Node, document: &Document) -> Option<usize> {
    ancestors(node)
        .find(|ancestor| {
            document
                .language
                .module_scope_kinds
                .contains(&ancestor.kind_name())
        })
        .map(|ancestor| ancestor.id())
}

/// The innermost callable a node is nested in, within the type the node is written in.
///
/// invariant: a method of a class that is itself written in a function is nested in none: it is
/// reached through its class.
fn enclosing_callable(node: Node, document: &Document) -> Option<usize> {
    ancestors(node)
        .take_while(|ancestor| !(document.language.is_class_definition)(*ancestor))
        .find(|ancestor| has_callable_view(document, *ancestor))
        .map(|ancestor| ancestor.id())
}

/// The definition a call calls, when the document proves which one it is: the only one the call
/// can see that takes the number of arguments it passes.
///
/// invariant: the call sees less than `Callee::definitions` holds. A method called on its own
/// object sees the methods of its type. A plain call sees the functions outside every type in its
/// own module, and the methods of the types around it only where the language calls them without
/// naming the object, so a built-in or imported `send(…)` is never taken for a method `send`.
/// invariant: a function nested in another is seen only by the calls written in that one, and
/// never by a call on an object, so a nested `print` is not what the rest of the file prints with.
/// decision: no guess is made. When two definitions could take the call, one of them with a
/// default value or a variable number of parameters for instance, the answer is `None`.
/// tradeoff: a function that another module defines and an import brings in is not looked up.
pub(super) fn called_definition<'tree>(
    callee: &Callee,
    site: &CallSite,
    call: Node,
    definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
    document: &Document,
) -> Option<Node<'tree>> {
    let module = enclosing_module(call, document);
    let types_in_scope: Vec<usize> = match document.language.calls_own_methods_by_plain_name {
        true => enclosing_types(call, document).collect(),
        false => Vec::new(),
    };
    let is_in_scope = |definition: &Definition| {
        definition.nested_in.is_none_or(|function| {
            callee.own_type.is_none() && ancestors(call).any(|ancestor| ancestor.id() == function)
        })
    };
    let sees = |definition: &Definition| {
        is_in_scope(definition)
            && match (callee.own_type, definition.own_type) {
                (Some(own_type), defined_in) => own_type.is_some() && own_type == defined_in,
                (None, Some(defined_in)) => {
                    types_in_scope.contains(&defined_in) || definition.nested_in.is_some()
                }
                (None, None) => definition.module == module,
            }
    };
    let passed = arguments_passed(callee, site, call, document);
    let mut called = callee
        .definitions(definitions, document)
        .into_iter()
        .filter(|definition| {
            sees(definition) && definition.accepts(passed, callee.own_type.is_some())
        });
    match (called.next(), called.next()) {
        (Some(only), None) => Some(only.anchor),
        _ => None,
    }
}

/// How many arguments a call passes, or `None` when its syntax does not say: it spreads a
/// collection over the parameters, or passes an argument outside its argument list.
///
/// decision: a method called on its own type and not on its object, a Rust `Self::put(self, x)`,
/// may pass the object as an argument of its own, so its number is not known either.
fn arguments_passed(
    callee: &Callee,
    site: &CallSite,
    call: Node,
    document: &Document,
) -> Option<usize> {
    let is_uncounted = |node: &Node| {
        document
            .language
            .uncounted_argument_kinds
            .contains(&node.kind_name())
    };
    let passes_the_object = callee.own_type.is_some() && site.method.is_none();
    // A lambda after the argument list is a child of the call, or of a second call around it.
    let around = call
        .parent()
        .filter(|parent| parent.kind_name() == call.kind_name());
    let is_counted = !passes_the_object
        && !site
            .arguments
            .iter()
            .any(|argument| is_uncounted(&argument.value))
        && ![Some(call), around]
            .into_iter()
            .flatten()
            .flat_map(children)
            .any(|child| is_uncounted(&child));
    is_counted.then_some(site.arguments.len())
}

/// The functions the document defines or binds to a name, by that name, in source order.
///
/// invariant: where functions of one name and different numbers of parameters are different
/// functions, the name ends in the number, as a call site writes it: `load/2`.
pub(super) fn definitions_by_name<'tree>(
    document: &Document<'tree>,
) -> BTreeMap<String, Vec<Definition<'tree>>> {
    let mut definitions: BTreeMap<String, Vec<Definition>> = BTreeMap::new();
    for callable in callables(document) {
        if callable.role == CallableRole::InlineAnonymous {
            continue;
        }
        if let Some(name) = &callable.binding_name {
            let name = match document.language.names_by_arity {
                true => format!("{name}/{}", callable.parameters.len()),
                false => name.clone(),
            };
            definitions.entry(name).or_default().push(Definition {
                anchor: callable.anchor,
                own_type: enclosing_types(callable.anchor, document).next(),
                module: enclosing_module(callable.anchor, document),
                nested_in: enclosing_callable(callable.anchor, document),
                arity: (!takes_varying_arguments(&callable, document))
                    .then_some(callable.parameters.len()),
                lists_receiver: lists_receiver(&callable, document),
            });
        }
    }
    definitions
}

/// Whether calls of a callable may pass it different numbers of arguments, by what is written
/// before its body.
fn takes_varying_arguments(callable: &CallableView, document: &Document) -> bool {
    let mut steps = walk(callable.anchor);
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        // A callable without a body is given itself for one.
        if node == callable.body && node != callable.anchor {
            steps.skip_children();
        } else if document
            .language
            .varying_parameter_kinds
            .contains(&node.kind_name())
        {
            return true;
        }
    }
    false
}

/// Whether a callable lists the object it works on as its first parameter, which a call on that
/// object does not pass: a Python `self` or `cls`, a Rust `self: Box<Self>`, or what the adapter
/// marks as the receiver.
///
/// invariant: a Rust `&self` is not among the parameters, so it is not listed.
fn lists_receiver(callable: &CallableView, document: &Document) -> bool {
    if (document.language.is_static_method)(callable.anchor, document.parsed) {
        return false;
    }
    let Some(parameter) = callable.parameters.first() else {
        return false;
    };
    let typed = (document.language.typed_parameter)(*parameter, document.parsed);
    let is_marked = typed.as_ref().is_some_and(|typed| typed.is_receiver);
    let name = typed.map_or_else(|| document.parsed.text_of(*parameter), |typed| typed.name);
    is_marked
        || document
            .language
            .own_receiver_prefixes
            .iter()
            .any(|prefix| prefix.trim_end_matches(['.', ':', '-', '>']) == name)
}
