//! What a call calls, for the impedance mismatch rule: the callee a call is counted under, and
//! the functions of the document it can be.
//!
//! Reading path: `Callee::of` (the written callee of one call) → `CalleeId::of` (a resolved
//! definition or the syntactic fallback) → `CalleeId::definitions` (the functions it can be) →
//! `Callee::is_a_function` (whether its result is read).

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::{Node, NodeKind};

use crate::analyze::Document;
use crate::detectors::callables::callables;
use crate::detectors::coherence::collection::is_import_node;
use crate::languages::{CallSite, CallableRole, CallableView, ImportKind};

/// The names an import statement brings into the document: each name it binds, and for an import
/// of a whole module the first name of its path, which is what a call then starts with.
pub(super) fn imported_names(node: Node, document: &Document) -> Vec<String> {
    if !is_import_node(document, node) {
        return Vec::new();
    }
    (document.language.import_info)(node, document.parsed)
        .into_iter()
        .flat_map(|import| {
            let module = (import.kind == ImportKind::Module)
                .then(|| {
                    import
                        .source
                        .split(['.', ':', '/'])
                        .next()
                        .map(str::to_owned)
                })
                .flatten();
            import
                .bindings
                .into_iter()
                .map(|binding| binding.local_name)
                .chain(module)
        })
        .collect()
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

/// The named module a node is written in, when the language has one.
fn enclosing_module(node: Node, document: &Document) -> Option<usize> {
    std::iter::successors(node.parent(), |node| node.parent())
        .find(|ancestor| {
            document
                .language
                .module_scope_kinds
                .contains(&ancestor.kind_name())
        })
        .map(|ancestor| ancestor.id())
}

/// Whether the callable's explicit parameter list contains the receiver passed before a member
/// access.
///
/// decision: use the adapter's receiver marker first, then the receiver names its call syntax
/// uses. Python includes `self` and `cls` in that list; Rust leaves its receiver node out; C#
/// marks an extension receiver as `this`.
fn has_receiver_parameter(callable: &CallableView, document: &Document) -> bool {
    if (document.language.is_static_method)(callable.anchor, document.parsed) {
        return false;
    }
    let Some(parameter) = callable.parameters.first() else {
        return false;
    };
    let typed = (document.language.typed_parameter)(*parameter, document.parsed);
    if typed
        .as_ref()
        .is_some_and(|parameter| parameter.is_receiver)
    {
        return true;
    }
    let name = typed
        .map(|parameter| parameter.name)
        .unwrap_or_else(|| document.parsed.text_of(*parameter));
    document
        .language
        .own_receiver_prefixes
        .iter()
        .any(|prefix| {
            let receiver = prefix.trim_end_matches(['.', ':', '-', '>']);
            name == receiver || (receiver == "Self" && name == "self")
        })
}

/// A definition identified by its syntax node, with the scope and signature that identify it.
///
/// decision: a resolved identity is used only when the document provides a unique definition.
/// The syntax node remains the identity within a document; module, type, name, arity, and receiver
/// record the evidence that selected it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ResolvedCallee {
    definition: usize,
    module: Option<usize>,
    own_type: Option<usize>,
    name: String,
    arity: usize,
    receiver: bool,
}

/// What the calls of a document are grouped by.
///
/// decision: a unique definition supplies a resolved identity. Otherwise the written name and
/// receiver are the fallback; ambiguous signatures are not guessed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CalleeId {
    Resolved(ResolvedCallee),
    Syntactic(Callee),
}

/// What the calls of a document are grouped by when no definition is resolved: the name a
/// function is called by and its written receiver.
///
/// invariant: `self.put` in two classes is two callees, since each class has its own `put`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Callee {
    pub(super) name: String,
    /// The type a call on the method's own object is written in; `None` for any other call.
    own_type: Option<Option<usize>>,
    /// The first name of the path, when the call invokes a member on it and it may be a value
    /// and not a module or a type: `counts` in `counts.entry`, `self` in `self.counts.entry`.
    /// `None` for a plain function, a method on its own object, and a path that starts with an
    /// uppercase letter.
    value_name: Option<String>,
}

impl Callee {
    /// The callee of a call site; `None` for a callee without a name.
    pub(super) fn of(site: &CallSite, call: Node, document: &Document) -> Option<Self> {
        let name = site.name.clone()?;
        let on_own_object = document
            .language
            .own_receiver_prefixes
            .iter()
            .any(|prefix| name.starts_with(prefix));
        let first_name = name.split(['.', ':', '-']).next().unwrap_or_default();
        let on_own_field = document
            .language
            .own_receiver_prefixes
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .is_some_and(|member| member.contains(['.', ':', '-']));
        let may_be_a_value = site.method.is_some()
            && (!on_own_object || on_own_field)
            && !first_name.starts_with(char::is_uppercase);
        Some(Self {
            own_type: on_own_object.then(|| enclosing_type(call, document)),
            value_name: may_be_a_value.then(|| first_name.to_owned()),
            name,
        })
    }

    /// Whether the callee is a function and not a method of some value, as far as the document
    /// says: a plain name, a method on its own object, or a member of a module or a type.
    ///
    /// decision: the constants callers pass to a method on a value, and what they do with its
    /// result, are not read. `metadata.get(key, "")`, `counts.entry(key).or_default()`, and
    /// `text.rsplit(',').next()` are how a library is meant to be used, and the file cannot
    /// say whose method it is. This also leaves out a method of the project's own type called
    /// on a value, `dfa.match_pattern(id, 0)`, which syntax cannot tell from the others. A path that starts with
    /// an uppercase letter is taken for a type, and where a member access can reach into a
    /// module, a path whose first name the document imports is taken for a module.
    pub(super) fn is_a_function(&self, imported: &BTreeSet<String>, document: &Document) -> bool {
        self.value_name.as_ref().is_none_or(|name| {
            document.language.member_access_reaches_modules && imported.contains(name)
        })
    }

    /// Whether the callee is a function of the language or its standard library, by the name
    /// it is called by; see `LanguageAdapter::builtin_functions`.
    ///
    /// invariant: where a function's name ends in its number of parameters, `element/2`, the
    /// list holds the name without it.
    pub(super) fn is_builtin(&self, document: &Document) -> bool {
        let name = match document.language.names_by_arity {
            true => self
                .name
                .rsplit_once('/')
                .map_or(&*self.name, |(name, _)| name),
            false => &self.name,
        };
        document.language.builtin_functions.contains(&name)
    }

    /// The definitions in the document this callee can be: for a method called on its own
    /// object, those of that name in the type the call is written in, and for any other call,
    /// every function of that name.
    ///
    /// decision: a call on the method's own object is never matched to a function outside its
    /// type. `self.send(…)` does not call a module-level `send`.
    pub(super) fn definitions<'defined, 'tree>(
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

impl CalleeId {
    /// The identity of a call, resolving a definition only when the source makes it unambiguous.
    ///
    /// decision: a single possible definition is enough. With several, a definition in the
    /// call's named module is preferred; arity may select one only within a known type context.
    /// Otherwise the syntactic identity is retained.
    pub(super) fn of<'tree>(
        callee: &Callee,
        site: &CallSite,
        call: Node,
        definitions: &BTreeMap<String, Vec<Definition<'tree>>>,
        document: &Document,
    ) -> Self {
        let candidates = callee.definitions(definitions, document);
        if candidates.len() == 1 {
            return Self::Resolved(candidates[0].resolved());
        }
        if callee.own_type == Some(None) {
            return Self::Syntactic(callee.clone());
        }
        let module = enclosing_module(call, document);
        let local: Vec<_> = candidates
            .iter()
            .filter(|definition| definition.module == module)
            .copied()
            .collect();
        let use_local = !local.is_empty();
        let candidates = if use_local { local } else { candidates };
        let same_module = !use_local
            && candidates
                .iter()
                .all(|definition| definition.module == module);
        let same_type = match callee.own_type {
            Some(own_type) => candidates
                .iter()
                .all(|definition| definition.own_type == own_type),
            None => candidates
                .iter()
                .all(|definition| definition.own_type.is_none()),
        };
        if (!use_local && !same_module) || !same_type {
            return Self::Syntactic(callee.clone());
        }
        let mut compatible = candidates.iter().filter(|definition| {
            let receiver = usize::from(definition.receiver && callee.own_type.is_some());
            definition.arity == site.arguments.len() + receiver
        });
        match (compatible.next(), compatible.next()) {
            (Some(definition), None) => Self::Resolved(definition.resolved()),
            _ => Self::Syntactic(callee.clone()),
        }
    }

    /// The definitions this identity can denote, used for anchoring and whether the file shapes
    /// the callee.
    pub(super) fn definitions<'defined, 'tree>(
        &self,
        definitions: &'defined BTreeMap<String, Vec<Definition<'tree>>>,
        document: &Document,
    ) -> Vec<&'defined Definition<'tree>> {
        match self {
            Self::Resolved(resolved) => definitions
                .values()
                .flatten()
                .filter(|definition| resolved.matches(definition))
                .collect(),
            Self::Syntactic(callee) => callee.definitions(definitions, document),
        }
    }
}

/// One function the document defines or binds to a name.
pub(super) struct Definition<'tree> {
    pub(super) anchor: Node<'tree>,
    /// The binding name without the language's arity suffix.
    name: String,
    /// The number of explicit parameters, including a receiver where the language writes one.
    arity: usize,
    /// Whether the first explicit parameter is the receiver passed before a member access.
    receiver: bool,
    /// The nearest named module containing the definition, when the language has one.
    module: Option<usize>,
    /// The type the function is defined in; `None` outside every type.
    own_type: Option<usize>,
}

impl Definition<'_> {
    /// The resolved identity of this definition.
    fn resolved(&self) -> ResolvedCallee {
        ResolvedCallee {
            definition: self.anchor.id(),
            module: self.module,
            own_type: self.own_type,
            name: self.name.clone(),
            arity: self.arity,
            receiver: self.receiver,
        }
    }
}

impl ResolvedCallee {
    /// Whether a definition has all the identity evidence recorded for this callee.
    fn matches(&self, definition: &Definition) -> bool {
        definition.anchor.id() == self.definition
            && definition.module == self.module
            && definition.own_type == self.own_type
            && definition.name == self.name
            && definition.arity == self.arity
            && definition.receiver == self.receiver
    }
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
        let arity = callable.parameters.len();
        let receiver = has_receiver_parameter(&callable, document);
        if let Some(name) = callable.binding_name {
            let key = match document.language.names_by_arity {
                true => format!("{name}/{arity}"),
                false => name.clone(),
            };
            definitions.entry(key).or_default().push(Definition {
                anchor: callable.anchor,
                name,
                arity,
                receiver,
                module: enclosing_module(callable.anchor, document),
                own_type: enclosing_type(callable.anchor, document),
            });
        }
    }
    definitions
}
