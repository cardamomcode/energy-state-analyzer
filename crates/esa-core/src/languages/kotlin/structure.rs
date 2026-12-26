//! # Kotlin structure
//!
//! What the Kotlin adapter knows about a file's structure: its imports, its classes, the role of
//! a lambda, and which declarations are compile-time constants.

use esa_grammars::{Node, NodeKind, ParsedSource};

use super::{
    ANONYMOUS_FUNCTION, FUNCTION_DECLARATION, FUNCTION_VALUE_PARAMETERS, LAMBDA_LITERAL,
    LAMBDA_PARAMETERS,
};
use crate::languages::structure::{
    AnonymousBindingScope, CallableRole, ImportBinding, ImportInfo, ImportKind,
};
use crate::traversal::{child_of_kind, children, named_children};

const IDENTIFIER: &str = "identifier";
pub const PROPERTY_DECLARATION: &str = "property_declaration";
pub const SOURCE_FILE: &str = "source_file";
const USER_TYPE: &str = "user_type";
/// How many identifiers the misparse of an annotated `const val` puts side by side: `const`,
/// `val`, and the name.
const MISPARSED_CONST_VAL_IDENTIFIERS: usize = 3;

/// The name a property declares, when it declares a single variable.
fn property_name(property: Node, parsed: &ParsedSource) -> Option<String> {
    child_of_kind(property, "variable_declaration")
        .and_then(|declaration| child_of_kind(declaration, IDENTIFIER))
        .map(|name| parsed.text_of(name))
}

/// The property a lambda or anonymous function is the value of: it is the last named child of the
/// declaration.
fn property_of(lambda: Node) -> Option<Node> {
    lambda.parent().filter(|property| {
        property.kind_name() == PROPERTY_DECLARATION
            && named_children(*property)
                .last()
                .is_some_and(|value| value.id() == lambda.id())
    })
}

/// Whether a node is a named function definition: a function declaration, or a lambda or an
/// anonymous function (`fun(x: Int) = …`) that is the value of a property, wherever the property
/// is declared.
///
/// decision: one written inline, as an argument or a trailing block, is no definition and
/// belongs to the function around it. One bound to a `val` is a function of its own: at the
/// top of the file, in a class, or inside a function.
/// tradeoff: a bound lambda or anonymous function is an extraction with a name, so logic moved
/// into one no longer counts toward the complexity of the function around it. One that captures
/// and mutates outer state is a weaker extraction, and this does not weigh that.
pub fn is_function_definition(node: Node) -> bool {
    match node.kind_name() {
        FUNCTION_DECLARATION => true,
        LAMBDA_LITERAL | ANONYMOUS_FUNCTION => property_of(node).is_some(),
        _ => false,
    }
}

/// The parameter list a function or lambda declares itself: the nearest list below it could
/// belong to a function nested in a lambda that declares none.
pub fn parameter_list(node: Node) -> Option<Node> {
    let kind = if node.kind_name() == LAMBDA_LITERAL {
        LAMBDA_PARAMETERS
    } else {
        FUNCTION_VALUE_PARAMETERS
    };
    child_of_kind(node, kind)
}

/// The role and name of a lambda: bound when it is the value of a property declared directly in
/// the file or in a class body, inline otherwise.
///
/// invariant: a lambda that is the value of a property declared anywhere else is inline, but
/// keeps the property's name.
/// decision: the role says where the binding is visible, for the module's structure: a file or
/// a class member is part of what the file offers, a local one is a detail of its function.
/// `is_function_definition` is wider on purpose: any lambda bound to a property is a function
/// of its own, local or not, for the detectors that analyze a function by itself.
pub fn anonymous_binding(node: Node, parsed: &ParsedSource) -> (CallableRole, Option<String>) {
    let Some(property) = property_of(node) else {
        return (CallableRole::InlineAnonymous, None);
    };
    let role = match property.parent().map(|owner| owner.kind_name()) {
        Some(SOURCE_FILE) => CallableRole::BoundAnonymous(AnonymousBindingScope::Module),
        Some("class_body") => CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember),
        _ => CallableRole::InlineAnonymous,
    };
    (role, property_name(property, parsed))
}

/// What an import brings in. `import a.b.C` imports the member `C` from `a.b`, and `import a.b.*`
/// is a wildcard import of `a.b`. A name without a dot, and an import without a qualified name,
/// import members from the whole text and bind nothing. `import a.b.C as D` binds `C` as `D`.
///
/// decision: the declaration is kept apart from its package, so coherence can see one API
/// feeding many names into a file.
pub fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    let members = |source: String, bindings| ImportInfo {
        kind: ImportKind::Members,
        source,
        bindings,
    };
    let qualified = child_of_kind(node, "qualified_identifier")
        .map(|name| parsed.text_of(name))
        .filter(|text| !text.is_empty());
    // invariant: the alias of `import a.b.C as D` is the identifier that stands directly in the
    // import, beside the qualified name; it is the name the file knows `C` by.
    let alias = child_of_kind(node, "identifier").map(|alias| parsed.text_of(alias));
    let info = match qualified {
        None => members(parsed.text_of(node), Vec::new()),
        Some(text) if child_of_kind(node, "*").is_some() => ImportInfo {
            kind: ImportKind::Wildcard,
            source: text,
            bindings: Vec::new(),
        },
        Some(text) => match text.rsplit_once('.') {
            None => members(text, Vec::new()),
            Some((package, name)) => members(
                package.to_owned(),
                vec![ImportBinding {
                    imported_name: name.to_owned(),
                    local_name: alias.unwrap_or_else(|| name.to_owned()),
                    supplier: None,
                }],
            ),
        },
    };
    vec![info]
}

/// Whether a property declaration carries the `const` modifier.
fn is_const_property(property: Node) -> bool {
    child_of_kind(property, "modifiers").is_some_and(|modifiers| {
        children(modifiers).into_iter().any(|modifier| {
            modifier.kind_name() == "property_modifier"
                && child_of_kind(modifier, "const").is_some()
        })
    })
}

/// Whether an assignment is an annotated `const val` that the grammar could not read.
///
/// decision: a leading annotation (`@VisibleForTesting const val X = 5`) makes the grammar parse
/// the line as an assignment to an annotated infix expression of three identifiers: `const`,
/// `val`, and the name. That exact shape is recognized, so such a constant is not reported as a
/// magic number.
fn is_misparsed_annotated_const(assignment: Node, parsed: &ParsedSource) -> bool {
    let identifiers: Vec<Node> = child_of_kind(assignment, "annotated_expression")
        .and_then(|annotated| child_of_kind(annotated, "infix_expression"))
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| part.kind_name() == IDENTIFIER)
        .collect();
    identifiers.len() == MISPARSED_CONST_VAL_IDENTIFIERS
        && parsed.text_of(identifiers[0]) == "const"
        && parsed.text_of(identifiers[1]) == "val"
}

/// Whether a node holds the arguments of an enum entry's constructor call.
///
/// decision: the entry names these values. Its class body is not covered, so numbers computed by
/// an entry's own members stay visible.
fn is_enum_entry_arguments(node: Node) -> bool {
    node.kind_name() == "value_arguments"
        && node
            .parent()
            .is_some_and(|parent| parent.kind_name() == "enum_entry")
}

/// Whether a node declares a compile-time constant or names the values of an enum entry.
///
/// decision: `const val` is enforced by the compiler, so it names a constant at any depth, for
/// example in a companion object. It is therefore a signal of its own and not part of the
/// module-level rule.
pub fn is_explicit_constant(node: Node, parsed: &ParsedSource) -> bool {
    match node.kind_name() {
        PROPERTY_DECLARATION => is_const_property(node),
        "assignment" => is_misparsed_annotated_const(node, parsed),
        _ => is_enum_entry_arguments(node),
    }
}

pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    node.child_by_field_name("name")
        .map(|name| parsed.text_of(name))
}

/// The name one supertype entry refers to: that of its type, or of the type its constructor call
/// names.
fn delegation_specifier_name(specifier: Node, parsed: &ParsedSource) -> Option<String> {
    let user_type = child_of_kind(specifier, USER_TYPE).or_else(|| {
        child_of_kind(specifier, "constructor_invocation")
            .and_then(|invocation| child_of_kind(invocation, USER_TYPE))
    })?;
    child_of_kind(user_type, IDENTIFIER).map(|name| parsed.text_of(name))
}

/// The supertypes of a class: `class A : B(), C` gives `B`, `C`.
pub fn base_class_names(node: Node, parsed: &ParsedSource) -> Vec<String> {
    child_of_kind(node, "delegation_specifiers")
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|part| part.kind_name() == "delegation_specifier")
        .filter_map(|specifier| delegation_specifier_name(specifier, parsed))
        .collect()
}

#[cfg(all(test, feature = "kotlin"))]
mod tests {
    use esa_grammars::Grammar;

    use super::*;
    use crate::languages::test_support::first;

    fn parse(source: &str) -> ParsedSource {
        ParsedSource::parse(Grammar::Kotlin, source).unwrap()
    }

    /// The kind, source, and bound names of the first import.
    fn import(source: &str) -> (ImportKind, String, Vec<String>) {
        let parsed = parse(source);
        let info = import_info(first(&parsed, "import"), &parsed).remove(0);
        let names = info
            .bindings
            .into_iter()
            .map(|binding| binding.local_name)
            .collect();
        (info.kind, info.source, names)
    }

    #[test]
    fn an_aliased_import_binds_the_alias_and_imports_the_member() {
        let parsed = parse("import a.b.C as D\n");
        let info = import_info(first(&parsed, "import"), &parsed).remove(0);
        assert_eq!(
            (info.kind, info.source.as_str(), info.bindings),
            (
                ImportKind::Members,
                "a.b",
                vec![ImportBinding {
                    imported_name: "C".to_owned(),
                    local_name: "D".to_owned(),
                    supplier: None,
                }]
            )
        );
    }

    #[test]
    fn an_import_names_one_member_of_its_package_and_a_star_is_a_wildcard() {
        assert_eq!(
            import("import a.b.C\n"),
            (ImportKind::Members, "a.b".to_owned(), vec!["C".to_owned()])
        );
        assert_eq!(
            import("import a.b.*\n"),
            (ImportKind::Wildcard, "a.b".to_owned(), Vec::new())
        );
        assert_eq!(
            import("import solo\n"),
            (ImportKind::Members, "solo".to_owned(), Vec::new())
        );
    }

    fn binding(source: &str) -> (CallableRole, Option<String>) {
        let parsed = parse(source);
        anonymous_binding(first(&parsed, "lambda_literal"), &parsed)
    }

    #[test]
    fn a_lambda_bound_to_a_file_or_class_property_is_bound_and_named() {
        let module = CallableRole::BoundAnonymous(AnonymousBindingScope::Module);
        let member = CallableRole::BoundAnonymous(AnonymousBindingScope::ClassMember);

        assert_eq!(
            binding("val f = { x: Int -> x }\n"),
            (module, Some("f".to_owned()))
        );
        assert_eq!(
            binding("class C {\n    val g = { 1 }\n}\n"),
            (member, Some("g".to_owned()))
        );
    }

    #[test]
    fn a_lambda_bound_elsewhere_is_inline_but_keeps_a_property_name() {
        assert_eq!(
            binding("fun o() {\n    val f = { 1 }\n}\n"),
            (CallableRole::InlineAnonymous, Some("f".to_owned()))
        );
        assert_eq!(
            binding("fun o() {\n    run({ 1 })\n}\n"),
            (CallableRole::InlineAnonymous, None)
        );
    }

    #[test]
    fn a_lambda_is_a_definition_when_bound_even_where_its_role_is_inline() {
        let definition = |source: &str| {
            let parsed = parse(source);
            is_function_definition(first(&parsed, LAMBDA_LITERAL))
        };
        assert!(definition("val f = { 1 }\n"), "a file-level val");
        assert!(
            definition("fun o() {\n    val f = { 1 }\n}\n"),
            "a local val"
        );
        assert!(!definition("fun o() {\n    run({ 1 })\n}\n"), "an argument");
    }

    #[test]
    fn an_anonymous_function_is_a_definition_when_bound_and_inline_as_an_argument() {
        let definition = |source: &str| {
            let parsed = parse(source);
            is_function_definition(first(&parsed, ANONYMOUS_FUNCTION))
        };
        assert!(definition("val f = fun(a: Int) = a\n"), "a file-level val");
        assert!(
            definition("fun o() {\n    val f = fun(a: Int) = a\n}\n"),
            "a local val"
        );
        assert!(
            !definition("fun o() {\n    run(fun(a: Int) = a)\n}\n"),
            "an argument"
        );

        let parsed = parse("fun o() {\n    val f = fun(a: Int) = a\n}\n");
        assert_eq!(
            anonymous_binding(first(&parsed, ANONYMOUS_FUNCTION), &parsed),
            (CallableRole::InlineAnonymous, Some("f".to_owned())),
            "a local one is inline by role and keeps its name"
        );
    }

    #[test]
    fn a_class_names_its_supertypes_whether_called_or_bare() {
        let parsed = parse("class A : B(1), C, D<T>\n");
        let class = first(&parsed, "class_declaration");

        assert_eq!(class_name(class, &parsed), Some("A".to_owned()));
        assert_eq!(base_class_names(class, &parsed), ["B", "C", "D"]);
    }

    #[test]
    fn a_const_val_is_an_explicit_constant_and_a_plain_val_is_not() {
        let constant = |source: &str| {
            let parsed = parse(source);
            is_explicit_constant(first(&parsed, PROPERTY_DECLARATION), &parsed)
        };

        assert!(constant("const val LIMIT = 30\n"));
        assert!(constant(
            "object O {\n    private const val LIMIT = 30\n}\n"
        ));
        assert!(!constant("val limit = 30\n"));
    }
}
