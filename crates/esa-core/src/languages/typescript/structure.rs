//! # TypeScript structure
//!
//! What the TypeScript adapter knows about a file's structure: its imports, its classes, and the
//! role of an arrow function or function expression.

use esa_grammars::{Node, ParsedSource};

use super::{COMMENT, EXPORT_STATEMENT, IDENTIFIER, IMPORT_STATEMENT, PROGRAM, STRING};
use crate::languages::structure::{
    AnonymousBindingScope, CallableRole, ImportBinding, ImportInfo, ImportKind,
};
use crate::traversal::{children, has_token, named_children};

const PUBLIC_FIELD_DEFINITION: &str = "public_field_definition";
const TYPE_IDENTIFIER: &str = "type_identifier";
const EXPORT_CLAUSE: &str = "export_clause";
const IMPORT_CLAUSE: &str = "import_clause";
const NAMED_IMPORTS: &str = "named_imports";
const IMPORT_SPECIFIER: &str = "import_specifier";
const STATIC: &str = "static";

/// Whether `node` is the `value` field of `owner`.
fn is_value_of(owner: Node, node: Node) -> bool {
    owner
        .child_by_field_name("value")
        .is_some_and(|value| value.id() == node.id())
}

fn name_of(owner: Node, parsed: &ParsedSource) -> Option<String> {
    owner
        .child_by_field_name("name")
        .map(|name| parsed.text_of(name))
}

/// What contains a declaration, looking through an `export` in front of it.
fn declaration_container(declaration: Node) -> Option<Node> {
    match declaration.parent() {
        Some(parent) if parent.kind() == EXPORT_STATEMENT => parent.parent(),
        parent => parent,
    }
}

/// The role and name of an arrow function or function expression: bound when it is the value of
/// a class field or of a variable declared directly in the program, inline otherwise.
///
/// invariant: a function that is the value of a variable declared anywhere else is inline, but
/// keeps the variable's name.
pub fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    match node.parent() {
        Some(field) if field.kind() == PUBLIC_FIELD_DEFINITION && is_value_of(field, node) => (
            CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember),
            name_of(field, parsed),
        ),
        Some(declarator)
            if declarator.kind() == "variable_declarator" && is_value_of(declarator, node) =>
        {
            let at_module_level = declarator
                .parent()
                .and_then(declaration_container)
                .is_some_and(|container| container.kind() == PROGRAM);
            let role = if at_module_level {
                CallableRole::BoundAnonymous(AnonymousBindingScope::Module)
            } else {
                CallableRole::InlineAnonymous
            };
            (role, name_of(declarator, parsed))
        }
        _ => (CallableRole::InlineAnonymous, None),
    }
}

/// One name of an import list: `name`, or `name as local`.
fn import_binding(specifier: Node, parsed: &ParsedSource) -> Option<ImportBinding> {
    let imported = specifier.child_by_field_name("name")?;
    let local = specifier.child_by_field_name("alias").unwrap_or(imported);
    Some(ImportBinding {
        imported_name: parsed.text_of(imported),
        local_name: parsed.text_of(local),
        supplier: None,
    })
}

/// The braced list of an import statement, when it has one.
fn named_imports(node: Node) -> Option<Node> {
    children(node)
        .into_iter()
        .find(|part| part.kind() == IMPORT_CLAUSE)
        .and_then(|clause| {
            children(clause)
                .into_iter()
                .find(|part| part.kind() == NAMED_IMPORTS)
        })
}

/// What an import statement brings in. Its source is the text of its string, quotes included.
/// With a braced list it imports members, one per name; any other form imports a module.
///
/// invariant: the names are the list's specifier nodes, so a comment inside the braces names
/// nothing and a `type` marker in front of a name is not part of it.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let source = children(node)
        .into_iter()
        .find(|part| part.kind() == STRING)
        .map_or_else(|| parsed.text_of(node), |string| parsed.text_of(string));
    let info = match named_imports(node) {
        Some(list) => ImportInfo {
            kind: ImportKind::Members,
            source,
            bindings: named_children(list)
                .into_iter()
                .filter(|item| item.kind() == IMPORT_SPECIFIER)
                .filter_map(|specifier| import_binding(specifier, parsed))
                .collect(),
        },
        None => ImportInfo {
            kind: ImportKind::Module,
            source,
            bindings: Vec::new(),
        },
    };
    vec![info]
}

/// Whether an import statement is `import type …`, which compilation erases.
///
/// decision: only the statement-level `type` keyword counts. An import whose names are each
/// marked `type` still loads the module under `verbatimModuleSyntax`, so it stays a runtime
/// dependency. Missing a type-only import errs toward counting it.
pub fn is_type_only_import(node: Node) -> bool {
    node.kind() == IMPORT_STATEMENT
        && children(node)
            .into_iter()
            .any(|part| !part.is_named() && part.kind() == "type")
}

/// The local names one part of an import clause introduces.
fn names_from_import(item: Node, parsed: &ParsedSource) -> Vec<String> {
    match item.kind() {
        IDENTIFIER => vec![parsed.text_of(item)],
        "namespace_import" => named_children(item)
            .last()
            .map(|name| parsed.text_of(*name))
            .into_iter()
            .collect(),
        "named_imports" => named_children(item)
            .into_iter()
            .filter(|part| part.kind() == "import_specifier")
            .filter_map(|specifier| {
                specifier
                    .child_by_field_name("alias")
                    .or_else(|| specifier.child_by_field_name("name"))
                    .map(|name| parsed.text_of(name))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The local names an import statement introduces.
fn imported_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    named_children(node)
        .into_iter()
        .filter(|part| part.kind() == "import_clause")
        .flat_map(named_children)
        .flat_map(|item| names_from_import(item, parsed))
        .collect()
}

fn has_source(node: Node) -> bool {
    node.child_by_field_name("source").is_some()
}

fn export_clauses(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|part| part.kind() == EXPORT_CLAUSE)
        .collect()
}

/// The local names an `export { … }` statement publishes. An `export … from` statement publishes
/// nothing local.
fn locally_exported_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    if node.kind() != EXPORT_STATEMENT || has_source(node) {
        return Vec::new();
    }
    export_clauses(node)
        .into_iter()
        .flat_map(named_children)
        .filter_map(|specifier| name_of(specifier, parsed))
        .collect()
}

/// Whether a top-level item only imports or republishes: an import, a comment, or an export
/// with a source or a clause.
fn is_barrel_item(node: Node) -> bool {
    match node.kind() {
        IMPORT_STATEMENT | COMMENT => true,
        EXPORT_STATEMENT => has_source(node) || !export_clauses(node).is_empty(),
        _ => false,
    }
}

/// Whether an import only exists to be republished by an `export { … }` of the same file.
///
/// decision: every name of the import must be exported and the file must be a pure barrel. A
/// mixed import stays a dependency, because the part used locally cannot be set aside.
pub fn is_re_export(_file_name: &str, node: Node, parsed: &ParsedSource) -> bool {
    let Some(program) = node.parent().filter(|parent| parent.kind() == PROGRAM) else {
        return false;
    };
    let items = named_children(program);
    let names = imported_names(node, parsed);
    let exports: Vec<String> = items
        .iter()
        .flat_map(|item| locally_exported_names(*item, parsed))
        .collect();
    items.iter().all(|item| is_barrel_item(*item))
        && !names.is_empty()
        && names.iter().all(|name| exports.contains(name))
}

/// A class, abstract or not; the grammar gives an abstract class its own node kind.
pub fn is_class_definition(node: Node) -> bool {
    matches!(
        node.kind(),
        "class_declaration" | "abstract_class_declaration"
    )
}

pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    children(node)
        .into_iter()
        .find(|part| part.kind() == TYPE_IDENTIFIER)
        .map(|name| parsed.text_of(name))
}

fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    children(node).into_iter().find(|part| part.kind() == kind)
}

/// What a class extends, then what it implements: `class A extends B implements C, D` gives
/// `B`, `C`, `D`.
///
/// invariant: the extended name is the text of the expression after `extends`, so it may be
/// qualified (`ns.Base`). Implemented names are the plain type identifiers only; a generic or
/// qualified one is left out.
pub fn base_class_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    let Some(heritage) = child_of_kind(node, "class_heritage") else {
        return Vec::new();
    };
    let extended = child_of_kind(heritage, "extends_clause")
        .and_then(|clause| {
            children(clause)
                .into_iter()
                .find(|part| part.kind() != "extends")
        })
        .map(|target| parsed.text_of(target));
    let implemented = child_of_kind(heritage, "implements_clause")
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| part.kind() == TYPE_IDENTIFIER)
        .map(|name| parsed.text_of(name));
    extended.into_iter().chain(implemented).collect()
}

/// Whether a method, or the class field a function is the value of, is declared `static`.
///
/// invariant: the test is for the `static` keyword, so a method that is merely named `static`
/// is not one.
pub fn is_static_method(node: Node, _: &ParsedSource) -> bool {
    let declaration = match node.parent() {
        Some(parent) if parent.kind() == PUBLIC_FIELD_DEFINITION => parent,
        _ => node,
    };
    has_token(declaration, STATIC)
}

#[cfg(all(test, feature = "typescript"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::traversal::{Step, walk};

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::TypeScript, source).unwrap()
    }

    /// The first node of the kind `kind`, in source order.
    fn first<'tree>(parsed: &'tree ParsedSource, kind: &str) -> Node<'tree> {
        for step in walk(parsed.tree().root_node()) {
            if let Step::Enter(node) = step
                && node.kind() == kind
                && node.is_named()
            {
                return node;
            }
        }
        panic!("no {kind} in the source");
    }

    /// The kind, source, and `imported>local` names of the first statement's import.
    fn import(source: &str) -> (ImportKind, String, Vec<String>) {
        let parsed = parse(source);
        let info = import_info(first(&parsed, IMPORT_STATEMENT), &parsed).remove(0);
        let names = info
            .bindings
            .iter()
            .map(|binding| format!("{}>{}", binding.imported_name, binding.local_name))
            .collect();
        (info.kind, info.source, names)
    }

    #[test]
    fn a_braced_import_binds_its_names_with_aliases_and_without_type_markers() {
        assert_eq!(
            import("import {\n  a,\n  b as c,\n  type D,\n} from \"./m\";\n"),
            (
                ImportKind::Members,
                "\"./m\"".to_owned(),
                vec!["a>a".to_owned(), "b>c".to_owned(), "D>D".to_owned()]
            )
        );
    }

    #[test]
    fn default_namespace_and_side_effect_imports_are_module_imports() {
        for source in [
            "import d from 'm';",
            "import * as ns from 'm';",
            "import 'm';",
        ] {
            assert_eq!(
                import(source),
                (ImportKind::Module, "'m'".to_owned(), Vec::new())
            );
        }
    }

    #[test]
    fn a_name_is_read_from_its_specifier_not_from_the_text() {
        assert_eq!(import("import { subtype as s } from 'm';").2, ["subtype>s"]);
        assert_eq!(
            import("import { type A, b /* c, d */, e as f } from 'm';").2,
            ["A>A", "b>b", "e>f"]
        );
    }

    #[test]
    fn only_a_statement_level_type_keyword_makes_an_import_type_only() {
        let type_only = |source: &str| {
            let parsed = parse(source);
            is_type_only_import(first(&parsed, IMPORT_STATEMENT))
        };

        assert!(type_only("import type { A } from 'm';"));
        assert!(!type_only("import { type A } from 'm';"));
        assert!(!type_only("import { A } from 'm';"));
    }

    fn re_exported(source: &str) -> bool {
        let parsed = parse(source);
        is_re_export("index.ts", first(&parsed, IMPORT_STATEMENT), &parsed)
    }

    #[test]
    fn an_import_is_a_re_export_when_a_pure_barrel_exports_every_name_of_it() {
        assert!(re_exported(
            "import d, { a, b as c } from './m';\n// barrel\nexport { d, a, c };\nexport * from './n';\n"
        ));
        assert!(re_exported("import * as ns from './m';\nexport { ns };\n"));
    }

    #[test]
    fn a_partly_exported_import_a_file_with_declarations_and_a_bare_import_are_not() {
        assert!(!re_exported("import { a, b } from './m';\nexport { a };\n"));
        assert!(!re_exported(
            "import { a } from './m';\nexport { a };\nconst x = 1;\n"
        ));
        assert!(!re_exported("import './m';\nexport * from './n';\n"));
    }

    fn binding(parsed: &ParsedSource, kind: &str) -> (CallableRole, Option<String>) {
        anonymous_binding(first(parsed, kind), parsed)
    }

    #[test]
    fn a_function_bound_in_the_program_or_a_class_field_is_bound_and_named() {
        let module = CallableRole::BoundAnonymous(AnonymousBindingScope::Module);
        let member = CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember);

        assert_eq!(
            binding(&parse("const f = () => 1;"), "arrow_function"),
            (module, Some("f".to_owned()))
        );
        assert_eq!(
            binding(
                &parse("export const g = function () {};"),
                "function_expression"
            ),
            (module, Some("g".to_owned()))
        );
        assert_eq!(
            binding(&parse("class C { h = () => 1; }"), "arrow_function"),
            (member, Some("h".to_owned()))
        );
    }

    #[test]
    fn a_function_bound_elsewhere_is_inline_but_keeps_a_variable_name() {
        assert_eq!(
            binding(
                &parse("function o() { const f = () => 1; }"),
                "arrow_function"
            ),
            (CallableRole::InlineAnonymous, Some("f".to_owned()))
        );
        assert_eq!(
            binding(&parse("run(() => 1);"), "arrow_function"),
            (CallableRole::InlineAnonymous, None)
        );
    }

    fn class_facts(parsed: &ParsedSource, kind: &str) -> (Option<String>, Vec<String>) {
        let class = first(parsed, kind);
        assert!(is_class_definition(class));
        (class_name(class, parsed), base_class_names(class, parsed))
    }

    #[test]
    fn a_class_names_what_it_extends_then_the_plain_types_it_implements() {
        assert_eq!(
            class_facts(
                &parse("class A extends ns.B implements C, D<T>, E {}"),
                "class_declaration"
            ),
            (
                Some("A".to_owned()),
                vec!["ns.B".to_owned(), "C".to_owned(), "E".to_owned()]
            )
        );
        assert_eq!(
            class_facts(&parse("abstract class F {}"), "abstract_class_declaration"),
            (Some("F".to_owned()), Vec::new())
        );
    }

    #[test]
    fn a_static_method_or_static_field_function_is_static() {
        let is_static = |source: &str, kind: &str| {
            let parsed = parse(source);
            is_static_method(first(&parsed, kind), &parsed)
        };

        assert!(is_static("class C { static m() {} }", "method_definition"));
        assert!(is_static(
            "class C { static f = () => 1; }",
            "arrow_function"
        ));
        assert!(!is_static("class C { m() {} }", "method_definition"));
        assert!(
            !is_static("class C { static() {} }", "method_definition"),
            "a method named static"
        );
    }
}
