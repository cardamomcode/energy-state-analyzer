//! # Block steps
//!
//! The size of a body in steps, as the oversized block rule measures it: its statements or
//! expressions, and those of everything nested in it.

use std::collections::HashSet;

use esa_grammars::{Node, NodeKind};

use super::callables::has_callable_view;
use super::cyclomatic::is_flat;
use crate::analyze::Document;
use crate::languages::branch_syntax::{chain_branches, loop_body};
use crate::languages::{Arm, CognitiveStructure, LanguageAdapter};
use crate::traversal::{Step, has_kind, is_comment, named_children, walk};

/// Whether a node is a callable of its own: a function definition or an anonymous function.
pub fn is_callable(document: &Document, node: Node) -> bool {
    let language = document.language;
    (language.is_function_definition)(node)
        || (language.cognitive_structure)(node, document.parsed)
            == Some(CognitiveStructure::Closure)
        || has_callable_view(document, node)
}

pub fn is_block(language: &LanguageAdapter, node: Node) -> bool {
    has_kind(node, language.kinds.block)
}

/// Whether the steps of a body are counted where its block is walked: the body is one block, or
/// its nodes are the children of one.
///
/// invariant: a comment or a `break` beside a block is not a second node. `case 1: { … } break;`
/// and `case 1: { … }` are the same body, so that the braces a formatter adds do not change
/// what the arm counts as.
fn is_counted_as_block(language: &LanguageAdapter, body: &[Node]) -> bool {
    let significant: Vec<&Node> = body
        .iter()
        .filter(|node| {
            !is_comment(**node) && !language.arm_syntax.terminators.contains(&node.kind_name())
        })
        .collect();
    significant.first().is_some_and(|first| {
        (significant.len() == 1 && is_block(language, **first))
            || first
                .parent()
                .is_some_and(|parent| is_block(language, parent))
    })
}

/// The steps a body adds where it is not a block: its nodes, less the links of a chain they sit
/// in.
///
/// invariant: the links of a chain are counted as the walk reaches them, and a body of the
/// nodes of a chain, as `a; b` is in F#, lists each node the chain holds. Each link holding
/// nodes of the body is taken off, so that `a; b` is the one step it begins with and its link.
fn steps_of_bare_body(language: &LanguageAdapter, body: &[Node]) -> usize {
    if body.is_empty() || is_counted_as_block(language, body) {
        return 0;
    }
    let steps = language.arm_syntax.unwrapped(body.to_vec());
    let links: HashSet<usize> = steps
        .iter()
        .filter_map(|step| step.parent())
        .filter(|parent| language.arm_syntax.chains.contains(&parent.kind_name()))
        .map(|parent| parent.id())
        .collect();
    if steps.is_empty() {
        0
    } else {
        steps.len().saturating_sub(links.len()).max(1)
    }
}

/// What counting the steps inside one step remembers between nodes.
#[derive(Default)]
struct Counted {
    /// The conditionals that continue another as its `else if`, by node identity.
    continued: HashSet<usize>,
    /// The blocks whose statements are not steps, by node identity: what holds the arms of a
    /// dispatch, and the body of an arm that only hands over.
    silent: HashSet<usize>,
}

/// The blocks between the body of an arm and its dispatch, innermost first, the body itself
/// included when it is a block.
fn blocks_up_to<'tree>(
    language: &LanguageAdapter,
    body: &[Node<'tree>],
    dispatch: Node<'tree>,
) -> Vec<Node<'tree>> {
    let mut found = Vec::new();
    let mut current = body.first().copied();
    while let Some(node) = current.filter(|node| *node != dispatch) {
        if is_block(language, node) {
            found.push(node);
        }
        current = node.parent();
    }
    found
}

/// The steps the arms of a dispatch add to the block the dispatch is in.
///
/// decision: an arm that only hands over adds nothing. The dispatch is one step of the block
/// it is in, however many such arms it has, so a table of cases never makes a block large.
/// invariant: an arm whose body is a block adds nothing here either. Its steps are counted
/// when the walk reaches the block, unless the arm only hands over; then the block is silent.
/// invariant: a block that holds the arms themselves is silent. An arm is not a step.
fn steps_of_arms<'tree>(
    document: &Document,
    node: Node<'tree>,
    arms: Vec<Arm<'tree>>,
    counted: &mut Counted,
) -> usize {
    let language = document.language;
    let mut total = 0;
    for arm in arms {
        let flat = is_flat(document, &arm);
        let mut blocks = blocks_up_to(language, &arm.body, node).into_iter();
        let in_block = is_counted_as_block(language, &arm.body);
        let own = blocks.next().filter(|_| in_block);
        counted.silent.extend(blocks.map(|block| block.id()));
        if flat {
            counted.silent.extend(own.map(|block| block.id()));
        } else if !in_block {
            total += language.arm_syntax.unwrapped(arm.body).len();
        }
    }
    total
}

/// The steps of a block's own statements, and the blocks that wrap them as their only content,
/// which are silent: they are read as what they hold.
///
/// invariant: `{ { a(); b() } }` has the steps of `{ a(); b() }`, as a wrapper around one thing
/// is read as that thing. The inner block is not walked again.
fn steps_of_block(document: &Document, block: Node, counted: &mut Counted) -> usize {
    let language = document.language;
    let mut current = block;
    loop {
        let items = named_children(current);
        let significant: Vec<Node> = items
            .iter()
            .copied()
            .filter(|node| {
                !is_comment(*node) && !language.arm_syntax.terminators.contains(&node.kind_name())
            })
            .collect();
        match significant[..] {
            [only] if is_block(language, only) => {
                counted.silent.insert(only.id());
                current = only;
            }
            _ => return language.arm_syntax.unwrapped(items).len(),
        }
    }
}

/// The steps the bodies nested in one node add, when the node has bodies.
///
/// invariant: a body that is a block adds nothing where its construct is visited. Its steps
/// are counted when the walk reaches the block, so that no step is counted twice.
/// invariant: a body that is not a block is one step, however it is written: `for (x of xs)
/// f(x)` has the body `f(x)` and a branch has the same steps with or without braces.
fn steps_of_bodies(document: &Document, node: Node, counted: &mut Counted) -> usize {
    let language = document.language;
    if is_block(language, node) {
        return if counted.silent.contains(&node.id()) {
            0
        } else {
            steps_of_block(document, node, counted)
        };
    }
    if let Some(dispatch) = (language.dispatch)(node, document.parsed) {
        return steps_of_arms(document, node, dispatch.arms, counted);
    }
    if has_kind(node, language.kinds.if_statement) && !counted.continued.contains(&node.id()) {
        let (branches, chain) = chain_branches(language, node);
        counted.continued.extend(chain.iter().map(Node::id));
        return branches
            .into_iter()
            .filter(|branch| !is_block(language, *branch))
            .count();
    }
    if language.loop_kinds.contains(&node.kind_name()) {
        return loop_body(language, node).map_or(0, |body| steps_of_bare_body(language, &[body]));
    }
    if let Some(region) = (language.error_handling_region)(node) {
        return std::iter::once(&region.protected_items)
            .chain(region.recovery_bodies.iter().map(|body| &body.items))
            .map(|items| steps_of_bare_body(language, items))
            .sum();
    }
    0
}

/// The steps inside one step of a body: those of every block and body nested in it, at any
/// depth, and one for each link of a chain.
///
/// decision: a callable defined inside the step is not looked into. It is a unit of its own,
/// measured as one, and it is one step of the body it is defined in.
fn nested_steps(document: &Document, step: Node) -> usize {
    let chains = document.language.arm_syntax.chains;
    let mut counted = Counted::default();
    let mut total = 0;
    let mut visits = walk(step);
    while let Some(visit) = visits.next() {
        let Step::Enter(node) = visit else { continue };
        if is_callable(document, node) {
            visits.skip_children();
            continue;
        }
        total += usize::from(chains.contains(&node.kind_name()))
            + steps_of_bodies(document, node, &mut counted);
    }
    total
}

/// The size of a body in steps: its statements or expressions, and those of everything nested
/// in it.
///
/// decision: steps, not lines. A formatter decides how many lines an expression takes, and it
/// must not decide whether a branch is reported.
/// decision: nested steps count. A branch that holds one `if` with forty statements in it is a
/// large branch, and counting only its own statements would call it one step.
/// invariant: a body that is one expression without anything nested is one step, as a flat arm
/// is.
pub fn size(document: &Document, body: &[Node]) -> usize {
    let language = document.language;
    // A body that is one block is its statements, also where the block is not a wrapper an
    // arm can be written without, as the body of an Erlang clause is not.
    let body = match body {
        [only] if is_block(language, *only) => named_children(*only),
        _ => body.to_vec(),
    };
    let steps = language.arm_syntax.unwrapped(body);
    steps.len()
        + steps
            .iter()
            .map(|step| nested_steps(document, *step))
            .sum::<usize>()
}
