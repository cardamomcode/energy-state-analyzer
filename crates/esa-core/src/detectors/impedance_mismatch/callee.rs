//! What a call calls, for the impedance mismatch rule: the callee a call is counted under, and
//! the functions of the document it can be.
//!
//! Reading path: `Callee::of` (the callee of one call) → `Callee::definitions` (the functions it
//! can be). Which one of several functions a call calls is decided in `definition`.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::Node;

use super::definition::{Definition, enclosing_module, enclosing_types};
use crate::analyze::Document;
use crate::detectors::coherence::collection::is_import_node;
use crate::languages::{CallSite, ImportKind, WrittenType};

/// What the imports of a document bring into it.
#[derive(Default)]
pub(super) struct Imports<'tree> {
    /// Each name an import binds.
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
                ImportKind::Wildcard | ImportKind::ScopeOpen => self.of_every_name.push(node),
                ImportKind::Module | ImportKind::Members | ImportKind::Header => {}
            }
            let bound = import.bindings.into_iter();
            self.names.extend(bound.map(|binding| binding.local_name));
        }
    }

    /// Whether a plain call of `callee` that is taken for a call of `definition` may call an
    /// imported function.
    ///
    /// decision: an import of every name counts only in a language where it can replace a
    /// definition, and only when it follows the definition in the same module. A definition
    /// that follows the import is the one a call finds.
    pub(super) fn may_replace(
        &self,
        callee: &Callee,
        definition: Node,
        document: &Document,
    ) -> bool {
        self.names.contains(&callee.name)
            || document.language.open_import_replaces_definitions
                && callee.own_type.is_none()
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
    pub(super) own_type: Option<Option<WrittenType>>,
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
        Some(Self {
            own_type: on_own_object.then(|| enclosing_types(call, document).into_iter().next()),
            name,
        })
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
                    .as_ref()
                    .is_none_or(|own_type| definition.own_type == *own_type)
            })
            .collect()
    }
}
