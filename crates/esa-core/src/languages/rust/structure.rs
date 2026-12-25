//! # Rust structure
//!
//! What the coherence checks take as a class in Rust: an `impl` block, named by the type it
//! implements, together with that type's declaration.

use esa_grammars::{Node, ParsedSource};

use crate::traversal::named_children;

pub const IMPL_ITEM: &str = "impl_item";
const TYPE_IDENTIFIER: &str = "type_identifier";
const SCOPED_TYPE_IDENTIFIER: &str = "scoped_type_identifier";
/// A type written around another: `Group<T>`, `&Group`, and `*const Group` are about `Group`.
const WRAPPING_TYPE_KINDS: [&str; 3] = ["generic_type", "reference_type", "pointer_type"];
/// The items that declare a type with fields or variants.
const TYPE_DECLARATION_KINDS: [&str; 3] = ["struct_item", "enum_item", "union_item"];
/// `type Name = Other;`
const TYPE_ALIAS: &str = "type_item";
const TYPE_FIELD: &str = "type";
/// The path that names the module an item is written in.
const OWN_MODULE: &str = "self";

/// The name a type of the surrounding module is written with, under generic arguments,
/// references, and pointers: `Group` for `Group<T>`, `&'a Group`, and `self::Group`. `None` for
/// a type reached through any other path, which is declared in another module, and for a type
/// with no single name, such as a tuple or a slice.
fn local_type_name(written: Node, parsed: &ParsedSource) -> Option<String> {
    let mut named = written;
    while WRAPPING_TYPE_KINDS.contains(&named.kind()) {
        named = named.child_by_field_name(TYPE_FIELD)?;
    }
    match named.kind() {
        TYPE_IDENTIFIER => Some(parsed.text_of(named)),
        SCOPED_TYPE_IDENTIFIER => {
            let path = named.child_by_field_name("path")?;
            let name = named.child_by_field_name("name")?;
            (parsed.text_of(path) == OWN_MODULE).then(|| parsed.text_of(name))
        }
        _ => None,
    }
}

/// The items among `items` that declare the type `name`: every struct, enum, and union of that
/// name, and for an alias of that name the alias and the declarations of the type it stands for.
///
/// invariant: every declaration of the name is returned, not the first — a type declared once
/// per `#[cfg]` holds the fields of each.
/// invariant: an alias is followed once per name, so aliases that name one another end.
fn declarations_named<'tree>(
    items: &[Node<'tree>],
    name: String,
    parsed: &ParsedSource,
) -> Vec<Node<'tree>> {
    let mut followed: Vec<String> = Vec::new();
    let mut pending = vec![name];
    let mut declarations = Vec::new();
    while let Some(name) = pending.pop() {
        if followed.contains(&name) {
            continue;
        }
        let declared = items.iter().copied().filter(|item| {
            (TYPE_DECLARATION_KINDS.contains(&item.kind()) || item.kind() == TYPE_ALIAS)
                && item
                    .child_by_field_name("name")
                    .is_some_and(|declared| parsed.text_of(declared) == name)
        });
        for item in declared {
            declarations.push(item);
            let aliased = (item.kind() == TYPE_ALIAS)
                .then(|| item.child_by_field_name(TYPE_FIELD))
                .flatten()
                .and_then(|aliased| local_type_name(aliased, parsed));
            pending.extend(aliased);
        }
        followed.push(name);
    }
    declarations
}

/// The declarations of the type an `impl` block implements that are written beside the block:
/// its structs, enums, and unions, and an alias with what it stands for. Empty for a type the
/// module does not declare.
///
/// decision: only the items of the block's own module are searched, and only for a type written
/// without a path or with `self::`. A type of the same name in another inline module is a
/// different type, and `impl wire::Socket` says the type is not this module's.
pub fn class_declarations<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<Node<'tree>> {
    let implemented = node.child_by_field_name(TYPE_FIELD);
    let name = implemented.and_then(|written| local_type_name(written, parsed));
    match (name, node.parent()) {
        (Some(name), Some(module)) => declarations_named(&named_children(module), name, parsed),
        _ => Vec::new(),
    }
}

/// The name of the class an `impl` block is. For a type declared beside the block it is the
/// declared name alone: `Group` for `impl<T> Group<T>` and for `impl Show for &Group`. For any
/// other type it is the type as written: `Vec<u8>`, `wire::Socket`.
///
/// invariant: every `impl` block of one declared type has the same name, the single token a
/// field of that type is written with.
/// decision: a type the module does not declare keeps its arguments and path. `impl Show for
/// Vec<u8>` is not a class named `Vec` that every field holding a `Vec` would refer to.
pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    let implemented = node.child_by_field_name(TYPE_FIELD)?;
    let declared = !class_declarations(node, parsed).is_empty();
    declared
        .then(|| local_type_name(implemented, parsed))
        .flatten()
        .or_else(|| Some(parsed.text_of(implemented)))
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use crate::detectors::coherence::coherence;
    use crate::detectors::test_support::rust_findings;
    use crate::options::Options;

    const METHODS: &str = "impl Occurrence {\n    fn start(&self) -> usize { self.span }\n}\nimpl Group {\n    fn size(&self) -> usize { self.copies.len() }\n}\n";

    /// The messages of the coherence findings in a file of two types with one method each.
    fn messages(declarations: &str) -> Vec<String> {
        let source = format!("{declarations}{METHODS}");
        rust_findings(coherence, &source, &Options::default())
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn two_types_with_no_field_of_the_other_are_unrelated() {
        let reported =
            messages("struct Occurrence { span: usize }\nstruct Group { copies: Vec<usize> }\n");
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("2 unrelated groups: {Occurrence} vs {Group}."),
            "{}",
            reported[0]
        );
    }

    #[test]
    fn a_field_or_a_variant_of_the_other_type_relates_two_types() {
        let related = [
            "struct Occurrence { span: usize }\nstruct Group { copies: Vec<Occurrence> }\n",
            "struct Occurrence { span: usize }\nenum Group { Empty, Of(Option<Box<Occurrence>>) }\n",
            "struct Occurrence { span: usize }\nunion Group { copies: Occurrence }\n",
            "struct Group { copies: Vec<usize> }\nstruct Occurrence { span: usize, of: Group }\n",
        ];
        for declarations in related {
            assert_eq!(
                messages(declarations),
                Vec::<String>::new(),
                "{declarations}"
            );
        }
    }

    #[test]
    fn a_declaration_in_another_module_is_not_the_type_of_the_block() {
        let reported = messages(
            "struct Occurrence { span: usize }\nstruct Group { copies: Vec<usize> }\nmod other { struct Group { copies: Vec<super::Occurrence> } }\n",
        );
        assert_eq!(reported.len(), 1);
    }

    /// The messages for a file of the given items followed by one method on `Occurrence`.
    fn messages_with_occurrence(items: &str) -> Vec<String> {
        let source = format!(
            "{items}impl Occurrence {{\n    fn start(&self) -> usize {{ self.span }}\n}}\n"
        );
        rust_findings(coherence, &source, &Options::default())
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn a_declared_type_is_named_alone_under_arguments_and_its_own_module() {
        let reported = messages_with_occurrence(
            "struct Occurrence { span: usize }\nstruct Group<T> { copies: Vec<T> }\nimpl<T> Group<T> {\n    fn size(&self) -> usize { 1 }\n}\nimpl std::fmt::Debug for self::Group<u8> {\n    fn fmt(&self) -> usize { 0 }\n}\n",
        );
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("3 classes in one file split into 2 unrelated groups: {Group, Group} vs {Occurrence}."),
            "{}",
            reported[0]
        );
    }

    #[test]
    fn a_reference_to_a_declared_type_has_the_fields_of_the_type() {
        let related = "struct Occurrence { span: usize }\nstruct Group { copies: Vec<Occurrence> }\nimpl<'a> Show for &'a Group {\n    fn show(&self) -> usize { 0 }\n}\nimpl Show for *const Group {\n    fn show(&self) -> usize { 0 }\n}\n";
        assert_eq!(messages_with_occurrence(related), Vec::<String>::new());
    }

    #[test]
    fn a_type_written_with_a_path_is_not_the_type_declared_beside_the_block() {
        let reported = messages_with_occurrence(
            "struct Occurrence { span: usize }\nstruct Group { copies: Vec<Occurrence> }\nmod wire { pub struct Group { size: usize } }\nimpl wire::Group {\n    fn size(&self) -> usize { self.size }\n}\n",
        );
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("{wire::Group} vs {Occurrence}."),
            "{}",
            reported[0]
        );
    }

    #[test]
    fn a_type_declared_elsewhere_keeps_its_arguments_and_is_no_field_s_type() {
        let reported = messages_with_occurrence(
            "struct Occurrence { span: usize, lines: Vec<u64>, name: String }\nimpl Show for Vec<u8> {\n    fn show(&self) -> usize { 0 }\n}\nimpl Show for String {\n    fn show(&self) -> usize { 0 }\n}\n",
        );
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("3 unrelated groups: {Vec<u8>} vs {String} vs {Occurrence}."),
            "{}",
            reported[0]
        );
    }

    #[test]
    fn every_declaration_of_a_name_is_read() {
        let related = "struct Occurrence { span: usize }\n#[cfg(unix)]\nstruct Group { size: usize }\n#[cfg(windows)]\nstruct Group { size: usize, copies: Vec<Occurrence> }\nimpl Group {\n    fn size(&self) -> usize { self.size }\n}\n";
        assert_eq!(messages_with_occurrence(related), Vec::<String>::new());
    }

    #[test]
    fn an_alias_has_the_fields_of_the_type_it_stands_for() {
        let related = "struct Occurrence { span: usize }\nstruct Raw<T> { size: T, copies: Vec<Occurrence> }\ntype Group = Raw<u16>;\nimpl Group {\n    fn size(&self) -> u16 { self.size }\n}\n";
        assert_eq!(messages_with_occurrence(related), Vec::<String>::new());
        let circular = "struct Occurrence { span: usize }\ntype Group = Other;\ntype Other = Group;\nimpl Group {\n    fn size(&self) -> u16 { 0 }\n}\n";
        assert_eq!(messages_with_occurrence(circular).len(), 1);
    }
}
