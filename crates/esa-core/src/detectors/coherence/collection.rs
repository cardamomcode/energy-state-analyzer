//! # Coherence collection
//!
//! One walk over a file that gathers what the coherence checks judge: the free functions, the
//! classes with their methods, and the imports.

use std::collections::BTreeSet;

use esa_grammars::{Node, NodeKind};

use crate::analyze::Document;
use crate::languages::{AnonymousBindingScope, CallableRole, CallableView, ImportInfo};
use crate::traversal::children;

/// One import and the statement that wrote it, where a finding about it is reported.
pub struct ImportSite<'tree> {
    pub info: ImportInfo,
    pub node: Node<'tree>,
    /// The statement only names types, so compilation erases it.
    pub type_only: bool,
}

/// A class and the callables that are its responsibilities: named definitions inside it and
/// anonymous callables bound directly in its body.
pub struct ClassInfo<'tree> {
    pub name: Option<String>,
    pub node: Node<'tree>,
    pub base_names: Vec<String>,
    /// The types the class holds in its fields, where the language declares them outside `node`
    /// and the type is the file's own.
    pub field_types: Option<BTreeSet<String>>,
    pub methods: Vec<CallableView<'tree>>,
}

/// Everything coherence scoring reads, each list in source order.
///
/// decision: a method belongs to its nearest enclosing class and is not a free function — a class
/// is already a responsibility boundary, judged by class relatedness and the god-class check.
#[derive(Default)]
pub struct Collected<'tree> {
    pub free_functions: Vec<CallableView<'tree>>,
    pub classes: Vec<ClassInfo<'tree>>,
    pub imports: Vec<ImportSite<'tree>>,
}

/// Where the walk stands: the nearest enclosing class, as an index into the collected classes,
/// and whether a callable encloses the node.
#[derive(Clone, Copy)]
struct Scope {
    class: Option<usize>,
    inside_callable: bool,
}

/// Whether a node is an import statement of the document's language.
pub(crate) fn is_import_node(document: &Document, node: Node) -> bool {
    let kinds = &document.language.kinds;
    let kind = node.kind_name();
    kinds.import_statement == Some(kind)
        || kinds.import_from_statement == Some(kind)
        || kinds.additional_import_kinds.contains(&kind)
}

/// The imports of an import statement that is not a re-export. An import whose source the adapter
/// could not read is named by the statement's whole text.
///
/// decision: a re-export supplies no work to the file, so counting it would grade a facade as
/// coupling. A type-only import is kept and marked; whether it counts is the project's choice.
fn import_sites<'tree>(document: &Document, node: Node<'tree>) -> Vec<ImportSite<'tree>> {
    let language = document.language;
    if !is_import_node(document, node)
        || (language.is_re_export)(document.file_name, node, document.parsed)
    {
        return Vec::new();
    }
    let type_only = (language.is_type_only_import)(node);
    (language.import_info)(node, document.parsed)
        .into_iter()
        .map(|info| {
            let source = if info.source.is_empty() {
                document.parsed.text_of(node)
            } else {
                info.source
            };
            ImportSite {
                info: ImportInfo { source, ..info },
                node,
                type_only,
            }
        })
        .collect()
}

impl<'tree> Collected<'tree> {
    /// File one callable under the responsibility its role selects.
    ///
    /// decision: only named definitions and callables bound directly in a module or class body
    /// are responsibilities; a callback or a returned closure is implementation detail.
    fn add_callable(&mut self, callable: CallableView<'tree>, enclosing_class: Option<usize>) {
        let method_of =
            |class: Option<usize>, collected: &mut Self, callable: CallableView<'tree>| {
                let Some(class) = class else { return };
                let methods = &mut collected.classes[class].methods;
                match (callable.continues, methods.last_mut()) {
                    (true, Some(first)) => first.absorb(callable),
                    _ => methods.push(callable),
                }
            };
        match callable.role {
            CallableRole::NamedDefinition if enclosing_class.is_none() => {
                match (callable.continues, self.free_functions.last_mut()) {
                    (true, Some(first)) => first.absorb(callable),
                    _ => self.free_functions.push(callable),
                }
            }
            CallableRole::BoundAnonymous(AnonymousBindingScope::Module) => {
                self.free_functions.push(callable)
            }
            CallableRole::NamedDefinition
            | CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember) => {
                method_of(enclosing_class, self, callable);
            }
            CallableRole::InlineAnonymous => {}
        }
    }

    /// Give each class the name and the field types of its type's declaration, where the
    /// language writes that declaration apart from the class.
    ///
    /// invariant: the adapter is asked once for all classes of the file, so it can read the
    /// file's declarations once however many classes there are.
    fn read_separate_declarations(&mut self, document: &Document) {
        let nodes: Vec<Node> = self.classes.iter().map(|class| class.node).collect();
        let declarations = (document.language.separate_declarations)(&nodes, document.parsed);
        for (class, declaration) in self.classes.iter_mut().zip(declarations) {
            if let Some(declaration) = declaration {
                class.name = Some(declaration.name);
                class.field_types = Some(declaration.field_types);
            }
        }
    }

    /// Collect what one node contributes and return the scope its children are visited in.
    fn visit(&mut self, document: &Document, node: Node<'tree>, scope: Scope) -> Scope {
        let language = document.language;
        let views = (language.callable_views)(node, document.parsed);
        let has_views = !views.is_empty();
        if !scope.inside_callable {
            views
                .into_iter()
                .for_each(|view| self.add_callable(view, scope.class));
        }
        if (language.is_class_definition)(node) {
            self.classes.push(ClassInfo {
                name: (language.class_name)(node, document.parsed),
                node,
                base_names: (language.base_class_names)(node, document.parsed),
                field_types: None,
                methods: Vec::new(),
            });
            return Scope {
                class: Some(self.classes.len() - 1),
                inside_callable: false,
            };
        }
        self.imports.extend(import_sites(document, node));
        Scope {
            inside_callable: scope.inside_callable || has_views,
            ..scope
        }
    }
}

/// Collect a document's free functions, classes, and imports.
///
/// invariant: a class starts a fresh scope for its subtree, so its methods are never free
/// functions and a nested class owns its own methods.
/// decision: a function defined inside another callable is that callable's implementation detail
/// and adds no responsibility; a class defined inside a callable still starts a boundary of its
/// own and its methods count.
pub fn collect<'tree>(document: &Document<'tree>) -> Collected<'tree> {
    let mut collected = Collected::default();
    let mut pending = vec![(
        document.parsed.tree().root_node(),
        Scope {
            class: None,
            inside_callable: false,
        },
    )];
    while let Some((node, scope)) = pending.pop() {
        let child_scope = collected.visit(document, node, scope);
        pending.extend(
            children(node)
                .into_iter()
                .rev()
                .map(|child| (child, child_scope)),
        );
    }
    collected.read_separate_declarations(document);
    collected
}
