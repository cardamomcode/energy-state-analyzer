//! What a call calls, for the impedance mismatch rule: the callee a call is counted under, and
//! the functions of the document it can be.
//!
//! Reading path: `Callee::of` (the callee of one call) → `Callee::definitions` (the functions it
//! can be) → `Callee::is_a_function` (whether its result is read). Which one of several functions
//! a call calls is decided in `definition`.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::Node;

use super::definition::{Definition, enclosing_module, enclosing_types};
use crate::analyze::Document;
use crate::detectors::coherence::collection::is_import_node;
use crate::languages::{CallSite, ImportKind};

/// What the imports of a document bring into it.
#[derive(Default)]
pub(super) struct Imports<'tree> {
    /// Each name an import binds, and for an import of a whole module the first name of its
    /// path, which is what a call then starts with.
    names: BTreeSet<String>,
    /// The imports of every name of a module, `from lib import *` or an F# `open`, which do not
    /// say what the names are.
    of_every_name: Vec<Node<'tree>>,
}

impl<'tree> Imports<'tree> {
    /// Add what a node imports, when it is an import statement.
    pub(super) fn add(&mut self, node: Node<'tree>, document: &Document) {
        if !is_import_node(document, node) {
            return;
        }
        for import in (document.language.import_info)(node, document.parsed) {
            match import.kind {
                ImportKind::Module => {
                    let first_name = import.source.split(['.', ':', '/']).next();
                    self.names.extend(first_name.map(str::to_owned));
                }
                ImportKind::Wildcard | ImportKind::ScopeOpen => self.of_every_name.push(node),
                ImportKind::Members | ImportKind::Header => {}
            }
            let bound = import.bindings.into_iter();
            self.names.extend(bound.map(|binding| binding.local_name));
        }
    }

    /// Whether a plain call of `callee` that is taken for a call of `definition` may call an
    /// imported function.
    ///
    /// decision: an import of every name counts only when it follows the definition in the same
    /// module. It may then replace the definition, as in Python and F#. A definition that
    /// follows the import is the one a call finds, and so is one in a Rust module whose child
    /// begins with `use super::*`.
    pub(super) fn may_replace(
        &self,
        callee: &Callee,
        definition: Node,
        document: &Document,
    ) -> bool {
        self.names.contains(&callee.name)
            || callee.own_type.is_none()
                && self.of_every_name.iter().any(|import| {
                    import.start_byte() > definition.start_byte()
                        && enclosing_module(*import, document)
                            == enclosing_module(definition, document)
                })
    }
}

/// What the calls of a document are grouped by: the name a function is called by and, for a
/// method called on its own object, the type the call is written in.
///
/// invariant: `self.put` in two classes is two callees, since each class has its own `put`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Callee {
    pub(super) name: String,
    /// The type a call on the method's own object is written in; `None` for any other call.
    pub(super) own_type: Option<Option<usize>>,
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
            own_type: on_own_object.then(|| enclosing_types(call, document).next()),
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
    pub(super) fn is_a_function(&self, imports: &Imports, document: &Document) -> bool {
        self.value_name.as_ref().is_none_or(|name| {
            document.language.member_access_reaches_modules && imports.names.contains(name)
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
