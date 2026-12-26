//! # Callbacks
//!
//! Tells a function that is only handed to calls by name inside the function around it. Nobody
//! writes the argument list of such a callback, so primitive obsession reports no swap risk for
//! it.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::{Node, NodeKind};

use super::callables::own_nodes;
use crate::analyze::Document;
use crate::languages::FunctionHead;
use crate::languages::structure::CallableRole;
use crate::traversal::{Step, walk};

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
pub fn is_callback<'tree>(
    document: &Document,
    head: &FunctionHead<'tree>,
    surroundings: &mut Surroundings<'tree>,
) -> bool {
    let language = document.language;
    let definition = head.parameters_root;
    let Some((name, role)) = (language.callable_views)(definition, document.parsed)
        .into_iter()
        .find_map(|view| view.binding_name.map(|name| (name, view.role)))
    else {
        return false;
    };
    let Some(enclosing) = surroundings.enclosing.get(&definition.id()).copied() else {
        return false;
    };
    let binding_start = match role {
        CallableRole::NamedDefinition => None,
        _ => definition.parent().map(|binding| binding.start_byte()),
    };
    let is_declaring_binding = |node: Node| {
        node.end_byte() <= definition.start_byte()
            && binding_start.is_some_and(|start| start <= node.start_byte())
    };
    let mut references = surroundings
        .references_in(document, enclosing)
        .get(&name)
        .into_iter()
        .flatten()
        .filter(|node| !is_declaring_binding(**node))
        .peekable();
    references.peek().is_some()
        && references.all(|node| (language.is_positional_call_argument)(*node))
}

/// What the functions of a document stand in: for a function head, the function definition
/// around it, and for such a definition, the variables its own nodes refer to.
///
/// decision: both are read once for the document and once for each enclosing function. A
/// function with a thousand local functions is otherwise walked a thousand times, and each
/// climb from a head to its enclosing function costs the depth of the tree for every step.
/// invariant: `enclosing` holds the nearest function definition strictly around the
/// `parameters_root` of each head that has one, by node identity. The references of a function
/// are those of `own_nodes`, by their text, in source order.
pub struct Surroundings<'tree> {
    enclosing: BTreeMap<usize, Node<'tree>>,
    references: BTreeMap<usize, BTreeMap<String, Vec<Node<'tree>>>>,
}

impl<'tree> Surroundings<'tree> {
    pub fn of(document: &Document<'tree>, heads: &[FunctionHead<'tree>]) -> Self {
        let roots: BTreeSet<usize> = heads.iter().map(|head| head.parameters_root.id()).collect();
        let mut enclosing = BTreeMap::new();
        let mut definitions: Vec<Node> = Vec::new();
        for step in walk(document.parsed.tree().root_node()) {
            match step {
                Step::Enter(node) => {
                    if let Some(around) = definitions.last().filter(|_| roots.contains(&node.id()))
                    {
                        enclosing.insert(node.id(), *around);
                    }
                    if (document.language.is_function_definition)(node) {
                        definitions.push(node);
                    }
                }
                Step::Leave(node) => {
                    if definitions.last() == Some(&node) {
                        definitions.pop();
                    }
                }
            }
        }
        Self {
            enclosing,
            references: BTreeMap::new(),
        }
    }

    /// The variable references among a function's own nodes, by the name they refer to.
    fn references_in(
        &mut self,
        document: &Document,
        function: Node<'tree>,
    ) -> &BTreeMap<String, Vec<Node<'tree>>> {
        self.references.entry(function.id()).or_insert_with(|| {
            let kinds = document.language.variable_reference_kinds;
            let mut by_name: BTreeMap<String, Vec<Node>> = BTreeMap::new();
            for node in own_nodes(document, function) {
                if kinds.contains(&node.kind_name()) {
                    by_name
                        .entry(document.parsed.text_of(node))
                        .or_default()
                        .push(node);
                }
            }
            by_name
        })
    }
}
