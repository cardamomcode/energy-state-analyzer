//! # Languages
//!
//! Per-grammar knowledge for the detectors. An adapter translates one grammar's node kinds into
//! the facts the shared detectors ask for; it never infers meaning the syntax does not show.

pub mod cognitive_syntax;
mod python;

use esa_grammars::{Grammar, Node, ParsedSource};

/// A boolean operator: `and` or `or`, however the grammar spells and nests it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperator {
    And,
    Or,
}

/// What a control-flow node adds to cognitive complexity before its bodies are visited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CognitiveIncrement {
    /// One, plus the current nesting level.
    Structural,
    /// One; the node continues an enclosing structure (`elif`, `else`).
    Hybrid,
    /// One; a jump that breaks linear flow.
    Fundamental,
}

/// The cognitive role of a node, normalized across grammars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CognitiveStructure<'tree> {
    /// A control-flow node with its increment and the children that are one level deeper.
    Flow(CognitiveIncrement, Vec<Node<'tree>>),
    /// An anonymous callable: its children are one level deeper and it adds nothing itself.
    Closure,
    /// Parentheses around one expression, transparent to a boolean operator sequence.
    BooleanGroup(Node<'tree>),
}

/// One independently analyzable callable: a named function or an anonymous one.
///
/// invariant: `anchor` is where a finding about the callable is reported, and `body` is the syntax
/// measured. They are the same node when the grammar gives the callable no separate body.
/// invariant: `parameters` holds the explicit parameters in source order, one node each. What the
/// grammar treats as a receiver, a capture, or an implicit value is the adapter's decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallableView<'tree> {
    pub anchor: Node<'tree>,
    pub body: Node<'tree>,
    pub parameters: Vec<Node<'tree>>,
}

/// What the detectors need to know about one grammar.
///
/// decision: a struct of data and plain functions, one static value per grammar — detectors stay
/// free of grammar names, and a grammar that lacks a construct lists nothing for it.
/// invariant: a hook with nothing to report returns `None`, an empty list, or `false`; it never
/// guesses. Hooks that read source text take the parsed source, because node offsets index it.
pub struct LanguageAdapter {
    /// Node kinds that open one more level of control-flow nesting.
    pub nesting_control_kinds: &'static [&'static str],
    /// Node kinds that are a decision for cyclomatic complexity, boolean operators excluded.
    pub decision_kinds: &'static [&'static str],
    /// The callables this node starts. Most nodes start none.
    pub callable_views: for<'tree> fn(Node<'tree>) -> Vec<CallableView<'tree>>,
    /// Whether this node is a named function definition.
    pub is_function_definition: fn(Node) -> bool,
    /// The boolean operator this node applies, when it is one.
    ///
    /// decision: a hook, not a node kind — several grammars use one binary-expression kind for
    /// every infix operator and only the operator token tells `and`/`or` apart.
    pub boolean_operator: fn(Node) -> Option<BooleanOperator>,
    /// Whether this node is the `else` of a `try`, which is a decision where other `else`s are not.
    pub is_try_else_clause: fn(Node) -> bool,
    /// The number of mutually exclusive outcomes of a multi-way decision, counting an implicit
    /// unmatched path when it has no fallback arm. `None` for an ordinary two-way decision.
    ///
    /// invariant: at least 1 — a decision always has a path through it.
    pub cyclomatic_branch_count: fn(Node, &ParsedSource) -> Option<usize>,
    /// The node's cognitive role, when it has one.
    pub cognitive_structure:
        for<'tree> fn(Node<'tree>, &ParsedSource) -> Option<CognitiveStructure<'tree>>,
}

/// The adapter for a grammar, or `None` while the grammar has not been ported.
///
/// invariant: a host must treat `None` as a failure of the run. A file that was not analyzed is
/// never reported as a file without findings.
pub fn adapter_for(grammar: Grammar) -> Option<&'static LanguageAdapter> {
    match grammar {
        Grammar::Python => Some(&python::ADAPTER),
        Grammar::FSharp
        | Grammar::TypeScript
        | Grammar::Tsx
        | Grammar::Kotlin
        | Grammar::Cpp
        | Grammar::CSharp
        | Grammar::Erlang
        | Grammar::Rust => None,
    }
}
