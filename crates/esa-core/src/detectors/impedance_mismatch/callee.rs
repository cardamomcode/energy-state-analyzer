//! What a call calls, for the impedance mismatch rule: the callee a call is counted under, and
//! the functions of the document it can be.
//!
//! Reading path: `Callee::of` (the callee of one call) → `definitions_by_name` and
//! `Callee::definitions` (the functions it can be) → `Callee::is_a_function` (whether its
//! result is read).

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::Node;

use crate::analyze::Document;
use crate::detectors::callables::callables;
use crate::detectors::coherence::collection::is_import_node;
use crate::languages::{CallSite, CallableRole, ImportKind};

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

/// What the calls of a document are grouped by: the name a function is called by and, for a
/// method called on its own object, the type the call is written in.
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

/// One function the document defines or binds to a name.
pub(super) struct Definition<'tree> {
    pub(super) anchor: Node<'tree>,
    /// The type the function is defined in; `None` outside every type.
    own_type: Option<usize>,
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
        if let Some(name) = callable.binding_name {
            let name = match document.language.names_by_arity {
                true => format!("{name}/{}", callable.parameters.len()),
                false => name,
            };
            definitions.entry(name).or_default().push(Definition {
                anchor: callable.anchor,
                own_type: enclosing_type(callable.anchor, document),
            });
        }
    }
    definitions
}
