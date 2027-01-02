//! How one call adapts to what it calls, for the impedance mismatch rule.
//!
//! Reading path: `adaptations` (what is done to each argument: a `conversion` or a `constant`) →
//! `result_handling` (what is done with the result).

use esa_grammars::{Node, NodeKind};

use crate::analyze::Document;
use crate::languages::{Argument, CallSite};
use crate::traversal::named_children;

/// Which argument of a call an adaptation is made to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Slot {
    /// The argument at this zero-based position.
    Position(usize),
    /// The argument passed by this name.
    Label(String),
    /// The value the call returns.
    Result,
}

/// One adaptation a call site makes: the argument or the result, and how it is written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Adaptation {
    pub(super) slot: Slot,
    /// The adaptation in full: `canonicalize_name(…)`, `….to_string()`, `"0"`, and for a
    /// result `.unwrap()`, `[0]`, `|> Option.defaultValue 0`. Calls agree on an adaptation when
    /// this text is the same; a message quotes it shortened.
    pub(super) written: String,
}

/// The adaptations a call makes, at most one per argument.
pub(super) fn adaptations(site: &CallSite, document: &Document) -> Vec<Adaptation> {
    site.arguments
        .iter()
        .enumerate()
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

/// What is done with the value a call returns, right where it is called, as written: a method
/// invoked on it, `.unwrap()` or `.map_err(Failure::Parse)`, a constant index into it, `[0]`,
/// or a function it is piped into, `|> Option.defaultValue 0`.
///
/// decision: a handling is written out with its arguments, so calls agree only when they pass
/// the method the same ones. `.map(…)` with a different closure at each call is each caller's
/// own work on the result and says nothing about the function, while `.map_err(Failure::Parse)`
/// at every call does.
/// decision: what is done with the result of a constructor or of a function of the language's
/// own collections is not read either; the caller decides that, see `callee_findings`.
/// decision: negating the result and wrapping it in a constructor are not read. Callers agree
/// on `!is_comment(node)` and `Err(Failure::new(…))` without the function having the wrong
/// shape.
/// invariant: what stands between the call and its use without changing the value, such as
/// parentheses, an `await`, or a Rust `?`, is looked through. A method the language dictates,
/// such as a Rust `clone`, is no handling.
/// invariant: the parentheses of a macro are not looked through. In `connect!(load(a)).unwrap()`
/// the `.unwrap()` handles what `connect!` gives, which says nothing about `load`.
pub(super) fn result_handling(call: Node, document: &Document) -> Option<String> {
    let language = document.language;
    let mut result = call;
    while let Some(parent) = result.parent().filter(|parent| {
        language
            .result_passthrough_kinds
            .contains(&parent.kind_name())
            && !document.parsed.is_macro_body(*parent)
    }) {
        result = parent;
    }
    if let Some(pipe) = (language.piped_into)(result, document.parsed) {
        return Some(on_one_line(&pipe));
    }
    let parent = result.parent()?;
    if language.subscript_kinds.contains(&parent.kind_name()) {
        return match named_children(parent)[..] {
            [value, index] if value == result => {
                constant(index, document).map(|index| format!("[{index}]"))
            }
            _ => None,
        };
    }
    // The member access is the parent, and the call that invokes the member is the member
    // access itself or the node around it.
    [Some(parent), parent.parent()]
        .into_iter()
        .flatten()
        .find_map(|invocation| {
            let site = (language.call_site)(invocation, document.parsed)?;
            let method = site.method.filter(|_| site.receiver == Some(result))?;
            let written = document.parsed.text_of(invocation);
            let handling = written.get(document.parsed.text_of(result).len()..)?;
            (!language.dictated_methods.contains(&method.as_str())).then(|| on_one_line(handling))
        })
}

/// A piece of source on one line: without the space around it, and with one space where it
/// has a line break or a run of spaces. A chain broken over lines is the same handling.
fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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
        let kind = node.kind_name();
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
