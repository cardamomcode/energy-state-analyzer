//! # Rust imports
//!
//! Reads a `use` declaration as the sources it depends on and the names it brings in.

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::structure::{ImportBinding, ImportInfo, ImportKind};
use crate::traversal::{children, named_children};

const USE_DECLARATION: &str = "use_declaration";
const PATH_SEPARATOR: &str = "::";
/// The top-level items a module may hold and still be only a facade over other modules.
const FACADE_ITEM_KINDS: [&str; 5] = [
    USE_DECLARATION,
    "line_comment",
    "block_comment",
    "attribute_item",
    "inner_attribute_item",
];

fn field_text(node: Node, field: &str, parsed: &ParsedSource) -> Option<String> {
    node.child_by_field_name(field)
        .map(|part| parsed.text_of(part))
}

/// The path of a `use` group, which the paths nested in it continue; empty at the top level.
struct GroupPath<'a>(&'a str);

impl GroupPath<'_> {
    /// A nested path joined onto this group's path.
    fn qualify(&self, path: &str) -> String {
        let Self(prefix) = self;
        if prefix.is_empty() {
            path.to_owned()
        } else {
            format!("{prefix}{PATH_SEPARATOR}{path}")
        }
    }
}

/// A name brought in under its own name.
fn unaliased(name: String) -> ImportBinding {
    ImportBinding {
        imported_name: name.clone(),
        local_name: name,
        supplier: None,
    }
}

/// What one leaf of a use tree imports, given the path of the group around it (empty at the top).
///
/// invariant: an alias or a scoped name that lacks one of its two fields yields nothing.
fn leaf_import(prefix: &str, item: Node, parsed: &ParsedSource) -> Option<ImportInfo> {
    let or_prefix = |own: String| {
        if prefix.is_empty() {
            own
        } else {
            prefix.to_owned()
        }
    };
    match item.kind_name() {
        // `path as alias`: the original path, bound under the alias.
        "use_as_clause" => {
            let path = field_text(item, "path", parsed)?;
            let alias = field_text(item, "alias", parsed)?;
            Some(ImportInfo {
                kind: ImportKind::Members,
                source: or_prefix(path.clone()),
                bindings: vec![ImportBinding {
                    imported_name: path,
                    local_name: alias,
                    supplier: None,
                }],
            })
        }
        // `path::name`: one member of the module it sits in.
        "scoped_identifier" => {
            let path = field_text(item, "path", parsed)?;
            let name = field_text(item, "name", parsed)?;
            Some(ImportInfo {
                kind: ImportKind::Members,
                source: GroupPath(prefix).qualify(&path),
                bindings: vec![unaliased(name)],
            })
        }
        // `path::*`: everything the path exports.
        "use_wildcard" => Some(ImportInfo {
            kind: ImportKind::Wildcard,
            source: named_children(item).first().map_or_else(
                || prefix.to_owned(),
                |path| GroupPath(prefix).qualify(&parsed.text_of(*path)),
            ),
            bindings: Vec::new(),
        }),
        // A bare name.
        _ => {
            let name = parsed.text_of(item);
            Some(ImportInfo {
                kind: ImportKind::Module,
                source: or_prefix(name.clone()),
                bindings: vec![unaliased(name)],
            })
        }
    }
}

/// A member's bindings as seen from the group with the path `source`: a name reached through a
/// nested path keeps that path, and the module that supplies it.
fn relative_bindings(source: &str, member: ImportInfo) -> Vec<ImportBinding> {
    let supplier = member.source.clone();
    let nested = member
        .source
        .strip_prefix(source)
        .and_then(|rest| rest.strip_prefix(PATH_SEPARATOR));
    match nested {
        None => member.bindings,
        Some(path) => member
            .bindings
            .into_iter()
            .map(|bound| ImportBinding {
                imported_name: GroupPath(path).qualify(&bound.imported_name),
                local_name: bound.local_name,
                supplier: Some(supplier.clone()),
            })
            .collect(),
    }
}

/// A `path::{…}` group as one import, from what its members import.
///
/// decision: a group is one dependency source, so dependency breadth counts it once. A wildcard
/// anywhere inside still makes the group a wildcard import.
/// decision: a name reached through a nested path keeps the path in its imported name, so
/// `use a::{b::{X, Y}, c::Z}` binds `b::X`, `b::Y`, and `c::Z` from `a`. Member fan-out can then
/// tell which module supplies each name.
fn group_import(source: String, members: Vec<ImportInfo>) -> ImportInfo {
    let kind = if members
        .iter()
        .any(|member| member.kind == ImportKind::Wildcard)
    {
        ImportKind::Wildcard
    } else if members.is_empty() {
        ImportKind::Module
    } else {
        ImportKind::Members
    };
    let bindings = members
        .into_iter()
        .flat_map(|member| relative_bindings(&source, member))
        .collect();
    ImportInfo {
        kind,
        source,
        bindings,
    }
}

/// One step of reading a use tree.
enum Task<'tree> {
    /// Read an item that sits in a group with this path.
    Read(String, Node<'tree>),
    /// Every member of the group with this path has been read.
    Close(String),
}

/// The state of reading a use tree: the imports collected so far, one list per group still
/// open, and the steps still to take.
///
/// invariant: the first list of `open` is the result, and it is never closed.
struct Reading<'tree> {
    open: Vec<Vec<ImportInfo>>,
    tasks: Vec<Task<'tree>>,
}

/// Add imports to the innermost open group.
fn collect(reading: &mut Reading, imports: impl IntoIterator<Item = ImportInfo>) {
    if let Some(group) = reading.open.last_mut() {
        group.extend(imports);
    }
}

/// Read one item that sits in a group with the path `prefix`: a leaf is collected, and a list
/// schedules its members.
///
/// invariant: members are scheduled last to first, so they are read first to last.
fn read_item<'tree>(
    reading: &mut Reading<'tree>,
    prefix: String,
    item: Node<'tree>,
    parsed: &ParsedSource,
) {
    let (prefix, members) = match item.kind_name() {
        "scoped_use_list" => {
            let source = field_text(item, "path", parsed)
                .map_or_else(|| prefix.clone(), |path| GroupPath(&prefix).qualify(&path));
            reading.open.push(Vec::new());
            reading.tasks.push(Task::Close(source.clone()));
            let list = item.child_by_field_name("list");
            (source, list.map(named_children).unwrap_or_default())
        }
        "use_list" => (prefix, named_children(item)),
        _ => return collect(reading, leaf_import(&prefix, item, parsed)),
    };
    reading.tasks.extend(
        members
            .into_iter()
            .rev()
            .map(|member| Task::Read(prefix.clone(), member)),
    );
}

/// Close the innermost group, whose path is `source`, and collect it as one import.
fn close_group(reading: &mut Reading, source: String) {
    let members = reading.open.pop().unwrap_or_default();
    collect(reading, [group_import(source, members)]);
}

/// What a use tree imports, in source order.
///
/// decision: the tree is read with an explicit stack, so the nesting of the source never becomes
/// the depth of the call stack.
fn read_use_tree<'tree>(root: Node<'tree>, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let mut reading = Reading {
        open: vec![Vec::new()],
        tasks: vec![Task::Read(String::new(), root)],
    };
    while let Some(task) = reading.tasks.pop() {
        match task {
            Task::Read(prefix, item) => read_item(&mut reading, prefix, item, parsed),
            Task::Close(source) => close_group(&mut reading, source),
        }
    }
    reading.open.pop().unwrap_or_default()
}

/// The sources and names a `use` declaration brings in.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    node.child_by_field_name("argument")
        .map(|argument| read_use_tree(argument, parsed))
        .unwrap_or_default()
}

/// Whether a top-level item only wires a module facade: an import, a comment, an attribute, or a
/// module declared without a body.
fn is_facade_item(item: Node) -> bool {
    match item.kind_name() {
        "mod_item" => item.child_by_field_name("body").is_none(),
        kind => FACADE_ITEM_KINDS.contains(&kind),
    }
}

/// Whether a `use` republishes what it imports: it has a visibility and sits at the top of a file
/// that holds nothing but facade items.
///
/// decision: the syntax decides, not the file name. A private `use` in `mod.rs`, and a public
/// one beside implementation work, are still dependencies of the file.
pub fn is_re_export(_file_name: &str, node: Node, _parsed: &ParsedSource) -> bool {
    node.parent()
        .filter(|parent| parent.kind_name() == "source_file")
        .is_some_and(|file| {
            children(node)
                .into_iter()
                .any(|child| child.kind_name() == "visibility_modifier")
                && named_children(file).into_iter().all(is_facade_item)
        })
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;

    /// Every import of the first declaration, as `Kind source [imported>local, …]`.
    fn imports(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        let declaration = named_children(parsed.tree().root_node())[0];
        import_info(declaration, &parsed)
            .into_iter()
            .map(|info| {
                let names: Vec<String> = info
                    .bindings
                    .iter()
                    .map(|bound| format!("{}>{}", bound.imported_name, bound.local_name))
                    .collect();
                format!("{:?} {} [{}]", info.kind, info.source, names.join(", "))
            })
            .collect()
    }

    #[test]
    fn a_bare_name_a_scoped_name_an_alias_and_a_wildcard_each_import_one_source() {
        assert_eq!(imports("use serde;"), ["Module serde [serde>serde]"]);
        assert_eq!(imports("use a::b::C;"), ["Members a::b [C>C]"]);
        assert_eq!(
            imports("use a::b::C as D;"),
            ["Members a::b::C [a::b::C>D]"]
        );
        assert_eq!(imports("use a::b::*;"), ["Wildcard a::b []"]);
    }

    #[test]
    fn a_group_is_one_source_and_nested_names_keep_their_path() {
        assert_eq!(
            imports("use a::{b::{X, Y}, c::Z, W, d::V as U};"),
            ["Members a [b::X>X, b::Y>Y, c::Z>Z, W>W, d::V>U]"]
        );
    }

    #[test]
    fn a_name_reached_through_a_nested_path_is_supplied_by_that_path() {
        let parsed = ParsedSource::parse(Grammar::Rust, "use a::{b::{X, Y}, W};").unwrap();
        let declaration = named_children(parsed.tree().root_node())[0];
        let info = import_info(declaration, &parsed).remove(0);
        let suppliers: Vec<&str> = info
            .bindings
            .iter()
            .map(|bound| bound.supplying_module(&info.source))
            .collect();
        assert_eq!(suppliers, ["a::b", "a::b", "a"]);
    }

    #[test]
    fn a_wildcard_anywhere_inside_makes_the_group_a_wildcard() {
        assert_eq!(
            imports("use a::{b::{X, c::*}, W};"),
            ["Wildcard a [b::X>X, W>W]"]
        );
    }

    #[test]
    fn an_unscoped_list_imports_each_item_on_its_own_and_an_empty_group_is_a_module() {
        assert_eq!(
            imports("use {a::B, c};"),
            ["Members a [B>B]", "Module c [c>c]"]
        );
        assert_eq!(imports("use a::{};"), ["Module a []"]);
    }

    fn re_exported(source: &str) -> bool {
        let parsed = ParsedSource::parse(Grammar::Rust, source).unwrap();
        let declaration = named_children(parsed.tree().root_node())
            .into_iter()
            .find(|item| item.kind_name() == USE_DECLARATION)
            .unwrap();
        is_re_export("mod.rs", declaration, &parsed)
    }

    #[test]
    fn a_public_use_in_a_file_of_declarations_only_is_a_re_export() {
        assert!(re_exported(
            "//! Facade.\nmod inner;\n#[doc(hidden)]\npub use inner::Thing;\n"
        ));
    }

    #[test]
    fn a_private_use_and_a_use_beside_implementation_are_not() {
        assert!(!re_exported("mod inner;\nuse inner::Thing;\n"));
        assert!(!re_exported("pub use inner::Thing;\nfn work() {}\n"));
        assert!(!re_exported("pub use inner::Thing;\nmod inner { }\n"));
    }
}
