//! # F# call arguments
//!
//! What the F# adapter knows about the arguments of a call. The grammar has no call node and no
//! argument list: `f a b` nests one application per argument, and `f (a, b)` applies a tuple.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::expressions::{CONST, INFIX_EXPRESSION, VARIABLE_REFERENCE};
use crate::languages::call_syntax::path_text;
use crate::languages::{Argument, CallSite};
use crate::traversal::{children, named_children};

pub const APPLICATION: &str = "application_expression";
pub const TUPLE: &str = "tuple_expression";
pub const PAREN_EXPRESSION: &str = "paren_expression";
const UNIT: &str = "unit";
/// The operator that passes the value before it to the function after it.
const PIPE: &str = "|>";
/// Every named kind a callee that is a name or a path of names may hold. The grammar reads a
/// path of three names, `figure.Caption.Trim`, as a member access on a path of two.
const NAME_KINDS: [&str; 4] = [
    VARIABLE_REFERENCE,
    "long_identifier",
    "identifier",
    DOT_EXPRESSION,
];
const DOT_EXPRESSION: &str = "dot_expression";

/// Whether a node is an argument of an application and not its callee, which is the first
/// child.
pub fn is_argument_of(application: Node, node: Node) -> bool {
    children(application).first() != Some(&node)
}

/// Whether a node is a `const` wrapping exactly a `bool`.
pub fn is_boolean_literal(node: Node, _parsed: &ParsedSource) -> bool {
    node.kind_name() == CONST
        && matches!(children(node).as_slice(), [only] if only.kind_name() == "bool")
}

/// Whether a tuple is the argument of an application, with or without parentheses around it:
/// `f (a, b)` puts a parenthesis node between the two.
fn is_tuple_argument(tuple: Node) -> bool {
    let mut current = tuple;
    while let Some(parent) = current.parent() {
        match parent.kind_name() {
            PAREN_EXPRESSION => current = parent,
            APPLICATION => return is_argument_of(parent, current),
            _ => return false,
        }
    }
    false
}

/// Whether a node is passed by position: the argument of an application, or an element of a
/// tuple that is the argument of one.
///
/// invariant: a named argument's value sits one level deeper, inside an infix expression, and
/// never counts.
pub fn is_positional_call_argument(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind_name() {
        APPLICATION => is_argument_of(parent, node),
        TUPLE => is_tuple_argument(parent),
        _ => false,
    }
}

fn callee_of(application: Node) -> Option<Node> {
    children(application).first().copied()
}

/// Whether a node is the only argument of its call.
///
/// decision: a curried call nests one application per argument. A literal shares its call when
/// its application applies another application, or is itself applied to a further argument. A
/// tuple element is never alone.
pub fn is_sole_call_argument(node: Node) -> bool {
    let Some(application) = node
        .parent()
        .filter(|parent| parent.kind_name() == APPLICATION)
    else {
        return false;
    };
    let applies_inner_call =
        callee_of(application).is_some_and(|callee| callee.kind_name() == APPLICATION);
    let is_applied_further = application
        .parent()
        .filter(|outer| outer.kind_name() == APPLICATION)
        .and_then(callee_of)
        .is_some_and(|callee| callee == application);
    !applies_inner_call && !is_applied_further
}

/// The value inside any parentheses around it.
fn without_parentheses(mut node: Node) -> Node {
    while node.kind_name() == PAREN_EXPRESSION {
        match named_children(node).as_slice() {
            [inner] => node = *inner,
            _ => break,
        }
    }
    node
}

/// The elements of a tuple in source order, or the node itself when it is no tuple. The grammar
/// nests a tuple of three as a pair whose second element is a pair.
fn tuple_elements(node: Node) -> Vec<Node> {
    let mut elements = Vec::new();
    let mut rest = node;
    while rest.kind_name() == TUPLE {
        match named_children(rest).as_slice() {
            [first, more] => {
                elements.push(*first);
                rest = *more;
            }
            _ => break,
        }
    }
    elements.push(rest);
    elements
}

/// Whether a node is `()`, which a call passes when it has nothing to pass.
fn is_unit(node: Node) -> bool {
    node.kind_name() == UNIT
        || (node.kind_name() == CONST
            && matches!(named_children(node).as_slice(), [only] if only.kind_name() == UNIT))
}

/// The value piped into a function and that function, when a node is `value |> function`.
fn piped<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<(Node<'tree>, Node<'tree>)> {
    if node.kind_name() != INFIX_EXPRESSION {
        return None;
    }
    match named_children(node)[..] {
        [value, operator, function] if parsed.text_of(operator) == PIPE => Some((value, function)),
        _ => None,
    }
}

/// The modules of the core library whose functions are made to be chained: one takes what
/// another returns.
const CHAINED_MODULES: [&str; 12] = [
    "Option",
    "ValueOption",
    "Result",
    "List",
    "Seq",
    "Array",
    "Map",
    "Set",
    "String",
    "Async",
    "Task",
    "Observable",
];

/// Whether what callers do with the result of a function of this name says nothing about its
/// shape: a union case or a constructor, written without a path and with an uppercase letter,
/// or a function of a core module, such as `List.map`.
pub fn result_says_nothing(name: &str) -> bool {
    match name.split_once('.') {
        Some((module, _)) => CHAINED_MODULES.contains(&module),
        None => name.starts_with(char::is_uppercase),
    }
}

/// Whether a function is called through a module or a type, `Option.defaultValue`, and not by
/// a plain name.
fn is_member(name: &str) -> bool {
    name.contains('.')
}

/// How a value is piped into a member of a module or a type, as written from the pipe on,
/// when a node is the value of `value |> Module.function`: `|> Option.defaultValue 0`.
///
/// decision: a pipe is read from one side only, so that one fact is one finding. Piping into
/// a member, `find key |> Option.defaultValue 0`, is how F# handles a result where another
/// language invokes a method on it, so it says something about `find`. Piping into a plain
/// function, `name |> canonicalize |> load wheel`, passes that function an argument, so it
/// says something about `load`; see `call_site`.
/// decision: piping into a union case or a constructor, `|> Fable.IdentExpr`, wraps the value
/// and is not read, like `Some(find key)`.
/// invariant: the grammar reads `v |> f a` as `(v |> f) a`, so what is written includes the
/// arguments of the application around the pipe.
pub fn piped_into(node: Node, parsed: &ParsedSource) -> Option<String> {
    let pipe = node.parent()?;
    let (value, function) = piped(pipe, parsed)?;
    let name = path_text(function, &NAME_KINDS, parsed).filter(|_| value == node)?;
    let wraps = name
        .rsplit('.')
        .next()
        .is_some_and(|last| last.starts_with(char::is_uppercase));
    if !is_member(&name) || wraps {
        return None;
    }
    let whole = pipe
        .parent()
        .filter(|outer| outer.kind_name() == APPLICATION && outer.named_child(0) == Some(pipe))
        .unwrap_or(pipe);
    parsed
        .text_of(whole)
        .get(parsed.text_of(value).len()..)
        .map(str::to_owned)
}

/// The call a node is: `f a b`, `f (a, b)`, `value.Method()`, or `b |> f a`.
///
/// decision: a sole tuple argument is read as the arguments of the call, since that is how a
/// method takes them, and `()` as none. A named argument inside a tuple keeps no label: its
/// value sits inside an infix expression, which no rule reads as an adaptation.
/// decision: a value piped into a plain function is the function's last argument, so
/// `b |> f a` and `f a b` are the same call. The grammar reads `b |> f a` as `(b |> f) a`: an
/// application whose callee is the pipe. A value piped into a member of a module or a type
/// is not among the arguments; see `piped_into`.
/// invariant: only the outermost application of a curried call is a site, and a pipe that an
/// application applies is part of that application's site.
pub fn call_site<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<CallSite<'tree>> {
    if ![APPLICATION, INFIX_EXPRESSION].contains(&node.kind_name()) {
        return None;
    }
    let is_applied_further = node
        .parent()
        .filter(|outer| outer.kind_name() == APPLICATION)
        .and_then(callee_of)
        .is_some_and(|callee| callee == node);
    if is_applied_further {
        return None;
    }
    let mut callee = node;
    let mut curried = Vec::new();
    while callee.kind_name() == APPLICATION {
        let [function, argument] = named_children(callee)[..] else {
            return None;
        };
        curried.push(without_parentheses(argument));
        callee = function;
    }
    curried.reverse();
    let values = match (piped(callee, parsed), curried.as_slice()) {
        (Some((value, function)), _) => {
            callee = function;
            let into_member =
                path_text(function, &NAME_KINDS, parsed).is_some_and(|name| is_member(&name));
            if !into_member {
                curried.push(without_parentheses(value));
            }
            curried
        }
        (None, []) => return None,
        (None, [only]) if is_unit(*only) => Vec::new(),
        (None, [only]) => tuple_elements(*only),
        (None, _) => curried,
    };
    let name = path_text(callee, &NAME_KINDS, parsed);
    let member_access = (callee.kind_name() == DOT_EXPRESSION).then(|| {
        (
            callee.child_by_field_name("base"),
            callee.child_by_field_name("field"),
        )
    });
    let method = match (&name, member_access) {
        (Some(name), _) => name.rsplit_once('.').map(|(_, member)| member.to_owned()),
        (None, Some((_, Some(field)))) => Some(parsed.text_of(field)),
        (None, _) => None,
    };
    Some(CallSite {
        name,
        method,
        receiver: member_access.and_then(|(base, _)| base),
        arguments: values
            .into_iter()
            .map(without_parentheses)
            .map(Argument::positional)
            .collect(),
    })
}

#[cfg(all(test, feature = "fsharp"))]
mod tests {
    use super::super::tests::{CALLS, lines};
    use crate::detectors::opaque_boolean::opaque_boolean;

    #[test]
    fn a_boolean_in_a_tuple_argument_is_opaque_with_or_without_parentheses() {
        assert_eq!(
            lines(opaque_boolean, "let g x =\n    setup (5, false)\n"),
            [1]
        );
        assert_eq!(
            lines(opaque_boolean, "let g x =\n    setup ((5, false))\n"),
            [1]
        );
        assert_eq!(
            lines(
                opaque_boolean,
                "let g x =\n    let pair = (5, false)\n    pair\n"
            ),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn a_boolean_is_opaque_only_among_other_curried_arguments() {
        assert_eq!(lines(opaque_boolean, CALLS), [5]);
    }
}
