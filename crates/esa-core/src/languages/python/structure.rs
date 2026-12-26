//! # Python structure
//!
//! What the Python adapter knows about a file's structure: its imports, its classes, and the
//! role of a lambda.

use super::literals::{IDENTIFIER, STRING};
use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::structure::{
    AnonymousBindingScope, CallableRole, ImportBinding, ImportInfo, ImportKind,
};
use crate::traversal::{child_of_kind, children, named_children};

pub const IMPORT_STATEMENT: &str = "import_statement";
pub const IMPORT_FROM_STATEMENT: &str = "import_from_statement";
const ASSIGNMENT: &str = "assignment";
const MODULE: &str = "module";
const BLOCK: &str = "block";
const CLASS_DEFINITION: &str = "class_definition";
const ALIASED_IMPORT: &str = "aliased_import";
const WILDCARD_IMPORT: &str = "wildcard_import";
const NAME_FIELD: &str = "name";
/// The name a package assigns its public names to.
const ALL_NAME: &str = "__all__";
const STATIC_METHOD: &str = "staticmethod";
/// The file that makes a directory a package.
const PACKAGE_INITIALIZER: &str = "__init__.py";

/// The nodes in the `name` field of an import statement: one per imported module or name.
fn imported(node: Node) -> Vec<Node> {
    node.children_by_field_name(NAME_FIELD, &mut node.walk())
        .collect()
}

/// The part of an imported item that names what is imported: the item itself, or the name in
/// front of `as`.
fn imported_part(item: Node) -> Node {
    (item.kind_name() == ALIASED_IMPORT)
        .then(|| item.child_by_field_name(NAME_FIELD))
        .flatten()
        .unwrap_or(item)
}

/// One name of a `from` import: `name`, or `name as local`.
fn import_binding(item: Node, parsed: &ParsedSource) -> ImportBinding {
    let imported = imported_part(item);
    let local = item.child_by_field_name("alias").unwrap_or(imported);
    ImportBinding {
        imported_name: parsed.text_of(imported),
        local_name: parsed.text_of(local),
        supplier: None,
    }
}

/// A `from source import names` statement. A statement the parser could not give a module
/// keeps its whole text as the source and binds nothing.
///
/// invariant: the names are the statement's name nodes, so a comment or a line break inside a
/// parenthesized list is not part of any name.
fn import_from_info(node: Node, parsed: &ParsedSource) -> ImportInfo {
    let Some(module) = node.child_by_field_name("module_name") else {
        return ImportInfo {
            kind: ImportKind::Members,
            source: parsed.text_of(node),
            bindings: Vec::new(),
        };
    };
    let source = parsed.text_of(module);
    let is_wildcard = children(node)
        .into_iter()
        .any(|part| part.kind_name() == WILDCARD_IMPORT);
    if is_wildcard {
        return ImportInfo {
            kind: ImportKind::Wildcard,
            source,
            bindings: Vec::new(),
        };
    }
    ImportInfo {
        kind: ImportKind::Members,
        source,
        bindings: imported(node)
            .into_iter()
            .map(|item| import_binding(item, parsed))
            .collect(),
    }
}

/// The imports of an import statement: one per module of `import a, b as c` (the alias is not
/// part of the source), or the one `from` import.
///
/// decision: a `from` import's names are kept apart from module imports — they enter the file's
/// own vocabulary, while a module import keeps its names qualified.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    if node.kind_name() == IMPORT_FROM_STATEMENT {
        return vec![import_from_info(node, parsed)];
    }
    imported(node)
        .into_iter()
        .map(|item| ImportInfo {
            kind: ImportKind::Module,
            source: parsed.text_of(imported_part(item)),
            bindings: Vec::new(),
        })
        .collect()
}

/// The names of a statement `__all__ = [...]` whose list or tuple holds only string literals.
fn static_all_names(statement: Node, parsed: &ParsedSource) -> Option<Vec<String>> {
    let [assignment] = named_children(statement)[..] else {
        return None;
    };
    let left = assignment.child_by_field_name("left")?;
    let right = assignment.child_by_field_name("right")?;
    let names = named_children(right);
    let is_static_list = assignment.kind_name() == ASSIGNMENT
        && parsed.text_of(left) == ALL_NAME
        && matches!(right.kind_name(), "list" | "tuple")
        && names.iter().all(|name| name.kind_name() == STRING);
    is_static_list.then(|| {
        names
            .into_iter()
            .map(|name| {
                child_of_kind(name, "string_content")
                    .map_or_else(String::new, |content| parsed.text_of(content))
            })
            .collect()
    })
}

/// Whether a top-level statement is one a package facade may hold: an import, a comment, a
/// docstring, or a static `__all__` list.
fn is_facade_item(node: Node, parsed: &ParsedSource) -> bool {
    match node.kind_name() {
        IMPORT_STATEMENT | IMPORT_FROM_STATEMENT | "comment" => true,
        "expression_statement" => {
            named_children(node)
                .iter()
                .any(|child| child.kind_name() == STRING)
                || static_all_names(node, parsed).is_some()
        }
        _ => false,
    }
}

/// The names an import marks as re-exported by aliasing them to themselves: `Name as Name`.
fn same_name_aliases(import: Node, parsed: &ParsedSource) -> Vec<String> {
    named_children(import)
        .into_iter()
        .filter(|child| child.kind_name() == "aliased_import")
        .filter_map(|alias| {
            let name = parsed.text_of(alias.child_by_field_name("name")?);
            let local = parsed.text_of(alias.child_by_field_name("alias")?);
            (name == local).then_some(local)
        })
        .collect()
}

/// Whether a `from` import in a package initializer only passes names on to the package's users.
///
/// decision: Python has no export keyword, so a relative import is a re-export only when the file
/// is a declarative facade and every name it binds is listed in a static `__all__` or aliased to
/// itself. An implicit import stays a dependency, and an initializer that does work keeps its
/// dependency breadth.
pub fn is_re_export(file_name: &str, node: Node, parsed: &ParsedSource) -> bool {
    let normalized = file_name.replace('\\', "/");
    let in_initializer = normalized.split('/').next_back() == Some(PACKAGE_INITIALIZER);
    let (Some(parent), Some(source)) = (node.parent(), node.child_by_field_name("module_name"))
    else {
        return false;
    };
    if !in_initializer || node.kind_name() != IMPORT_FROM_STATEMENT || parent.kind_name() != MODULE
    {
        return false;
    }
    let items = named_children(parent);
    let mut public_names: Vec<String> = items
        .iter()
        .filter_map(|item| static_all_names(*item, parsed))
        .flatten()
        .collect();
    public_names.extend(same_name_aliases(node, parsed));
    let bindings = import_from_info(node, parsed).bindings;
    source.kind_name() == "relative_import"
        && items.iter().all(|item| is_facade_item(*item, parsed))
        && !bindings.is_empty()
        && bindings
            .iter()
            .all(|binding| public_names.contains(&binding.local_name))
}

/// The role and name of a lambda: bound when it is the whole right side of an assignment that
/// stands directly in a module or a class body, inline otherwise. Aliases are not followed.
pub fn anonymous_binding(lambda: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let assignment = lambda.parent().filter(|parent| {
        parent.kind_name() == ASSIGNMENT
            && parent
                .child_by_field_name("right")
                .is_some_and(|right| right == lambda)
    });
    let Some(assignment) = assignment else {
        return (CallableRole::InlineAnonymous, None);
    };
    let name = assignment
        .child_by_field_name("left")
        .filter(|left| left.kind_name() == IDENTIFIER)
        .map(|left| parsed.text_of(left));
    let container = assignment.parent().and_then(|statement| statement.parent());
    let in_class_body = |block: Node| {
        block.kind_name() == BLOCK
            && block
                .parent()
                .is_some_and(|owner| owner.kind_name() == CLASS_DEFINITION)
    };
    let role = match container {
        Some(module) if module.kind_name() == MODULE => {
            CallableRole::BoundAnonymous(AnonymousBindingScope::Module)
        }
        Some(block) if in_class_body(block) => {
            CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember)
        }
        _ => CallableRole::InlineAnonymous,
    };
    (role, name)
}

pub fn is_class_definition(node: Node) -> bool {
    node.kind_name() == CLASS_DEFINITION
}

pub fn class_name(class: Node, parsed: &ParsedSource) -> Option<String> {
    class
        .child_by_field_name(NAME_FIELD)
        .map(|name| parsed.text_of(name))
}

/// The base classes as written: `class Foo(Bar, pkg.Baz)` has `Bar` and `pkg.Baz`. A keyword
/// argument such as `metaclass=Meta` is not a base.
pub fn base_class_names(class: Node, parsed: &ParsedSource) -> Vec<String> {
    class
        .child_by_field_name("superclasses")
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|base| matches!(base.kind_name(), IDENTIFIER | "attribute"))
        .map(|base| parsed.text_of(base))
        .collect()
}

/// Whether a function is decorated with exactly `@staticmethod`.
pub fn is_static_method(function: Node, parsed: &ParsedSource) -> bool {
    function
        .parent()
        .filter(|parent| parent.kind_name() == "decorated_definition")
        .is_some_and(|decorated| {
            children(decorated).into_iter().any(|child| {
                child.kind_name() == "decorator"
                    && matches!(named_children(child)[..], [name]
                        if name.kind_name() == IDENTIFIER && parsed.text_of(name) == STATIC_METHOD)
            })
        })
}

#[cfg(all(test, feature = "python"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;

    /// The imports of the first statement of `source`.
    fn imports(source: &str) -> Vec<ImportInfo> {
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        let statement = named_children(parsed.tree().root_node())[0];
        import_info(statement, &parsed)
    }

    fn import(kind: ImportKind, source: &str, bindings: &[(&str, &str)]) -> ImportInfo {
        let bindings = bindings
            .iter()
            .map(|(imported, local)| ImportBinding {
                imported_name: (*imported).to_owned(),
                local_name: (*local).to_owned(),
                supplier: None,
            })
            .collect();
        ImportInfo {
            kind,
            source: source.to_owned(),
            bindings,
        }
    }

    #[test]
    fn a_module_import_yields_one_source_per_module_without_aliases() {
        assert_eq!(
            imports("import os.path, json as j\n"),
            [
                import(ImportKind::Module, "os.path", &[]),
                import(ImportKind::Module, "json", &[])
            ]
        );
    }

    #[test]
    fn a_from_import_binds_its_names_and_a_star_is_a_wildcard() {
        assert_eq!(
            imports("from a.b import (\n    c,\n    d as e,\n)\n"),
            [import(
                ImportKind::Members,
                "a.b",
                &[("c", "c"), ("d", "e")]
            )]
        );
        assert_eq!(
            imports("from a import (\n    b,  # one, two\n    c,\n)\n"),
            [import(ImportKind::Members, "a", &[("b", "b"), ("c", "c")])],
            "a comment in the list names nothing"
        );
        assert_eq!(
            imports("from . import x\n"),
            [import(ImportKind::Members, ".", &[("x", "x")])]
        );
        assert_eq!(
            imports("from .pkg import *\n"),
            [import(ImportKind::Wildcard, ".pkg", &[])]
        );
    }

    /// Whether the first import of an `__init__.py` with this source is a re-export.
    fn re_exports(source: &str) -> bool {
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        let import = named_children(parsed.tree().root_node())
            .into_iter()
            .find(|node| node.kind_name() == IMPORT_FROM_STATEMENT)
            .unwrap();
        is_re_export("pkg/__init__.py", import, &parsed)
    }

    #[test]
    fn a_relative_import_in_a_facade_is_a_re_export_when_every_name_is_public() {
        assert!(re_exports(
            "\"\"\"Doc.\"\"\"\nfrom .part import A, B\n__all__ = [\"A\", \"B\"]\n"
        ));
        assert!(re_exports("from .part import A as A\n"));
        assert!(!re_exports("from .part import A, B\n__all__ = [\"A\"]\n"));
        assert!(!re_exports("from part import A\n__all__ = [\"A\"]\n"));
        assert!(!re_exports(
            "from .part import A\n__all__ = [\"A\"]\nsetup()\n"
        ));
    }

    #[test]
    fn only_a_package_initializer_re_exports() {
        let source = "from .part import A as A\n";
        let parsed = ParsedSource::parse(Grammar::Python, source).unwrap();
        let import = named_children(parsed.tree().root_node())[0];
        assert!(!is_re_export("pkg/module.py", import, &parsed));
        assert!(is_re_export("C:\\pkg\\__init__.py", import, &parsed));
    }
}
