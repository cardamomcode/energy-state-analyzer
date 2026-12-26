//! # Rust structure
//!
//! What the coherence checks take as a class in Rust: an `impl` block, named by the type it
//! implements, together with what that type's declaration holds.

use std::collections::{BTreeMap, BTreeSet};

use esa_grammars::{Node, NodeKind, ParsedSource};

use crate::languages::SeparateDeclaration;
use crate::traversal::{Step, named_children, walk};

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
const NAME_FIELD: &str = "name";
/// The path that names the module an item is written in.
const OWN_MODULE: &str = "self";

/// The type declarations of one module by name: its structs, enums, unions, and aliases. A name
/// declared several times, once per `#[cfg]`, has every declaration.
type ModuleTypes<'tree> = BTreeMap<String, Vec<Node<'tree>>>;

/// The name of the class an `impl` block is, when its type has no declaration to name it: the
/// type as written, `Vec<u8>` or `wire::Socket`.
pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    node.child_by_field_name(TYPE_FIELD)
        .map(|implemented| parsed.text_of(implemented))
}

/// Whether a path-qualified type is written as its own module's: `self::Group`.
fn is_in_own_module(scoped: Node, parsed: &ParsedSource) -> bool {
    scoped
        .child_by_field_name("path")
        .is_some_and(|path| parsed.text_of(path) == OWN_MODULE)
}

/// The name a type of the surrounding module is written with, under generic arguments,
/// references, and pointers: `Group` for `Group<T>`, `&'a Group`, and `self::Group`. `None` for
/// a type reached through any other path, which is declared in another module, and for a type
/// with no single name, such as a tuple or a slice.
fn local_type_name(written: Node, parsed: &ParsedSource) -> Option<String> {
    let mut named = written;
    while WRAPPING_TYPE_KINDS.contains(&named.kind_name()) {
        named = named.child_by_field_name(TYPE_FIELD)?;
    }
    match named.kind_name() {
        TYPE_IDENTIFIER => Some(parsed.text_of(named)),
        SCOPED_TYPE_IDENTIFIER if is_in_own_module(named, parsed) => named
            .child_by_field_name(NAME_FIELD)
            .map(|name| parsed.text_of(name)),
        _ => None,
    }
}

/// The names of the types written beneath a node that the surrounding module could declare.
///
/// invariant: only a type name counts. A field's name, a variant's name, and a lifetime are not
/// types, though they may be spelled like one.
/// invariant: the last name of a path counts only after `self::`. `std::io::Error` is not the
/// module's `Error`.
fn type_names_in(node: Node, parsed: &ParsedSource) -> Vec<String> {
    let is_foreign = |name: Node| {
        name.parent().is_some_and(|scoped| {
            scoped.kind_name() == SCOPED_TYPE_IDENTIFIER
                && scoped.child_by_field_name(NAME_FIELD).map(|last| last.id()) == Some(name.id())
                && !is_in_own_module(scoped, parsed)
        })
    };
    walk(node)
        .filter_map(|step| match step {
            Step::Enter(name) if name.kind_name() == TYPE_IDENTIFIER && !is_foreign(name) => {
                Some(parsed.text_of(name))
            }
            _ => None,
        })
        .collect()
}

/// The type declarations among a module's items, by name.
fn module_types<'tree>(module: Node<'tree>, parsed: &ParsedSource) -> ModuleTypes<'tree> {
    let mut types = ModuleTypes::new();
    for item in named_children(module) {
        let declares_type =
            TYPE_DECLARATION_KINDS.contains(&item.kind_name()) || item.kind_name() == TYPE_ALIAS;
        if let Some(name) = item
            .child_by_field_name(NAME_FIELD)
            .filter(|_| declares_type)
        {
            types.entry(parsed.text_of(name)).or_default().push(item);
        }
    }
    types
}

/// The type an alias stands for, as written; `None` for a declaration that is not an alias.
fn aliased_type(item: Node) -> Option<Node> {
    (item.kind_name() == TYPE_ALIAS)
        .then(|| item.child_by_field_name(TYPE_FIELD))
        .flatten()
}

/// The names of the types a type of the module holds: those written in every declaration of the
/// name, and, where the name is an alias, in the declarations of the type it stands for. A held
/// name that is itself an alias also holds what the alias is written with, so a field of
/// `type Bill = Invoice` holds `Invoice`.
///
/// invariant: every declaration of a name is read, not the first.
/// invariant: an alias is followed once per name, so aliases that name one another end.
fn held_types(types: &ModuleTypes, name: &str, parsed: &ParsedSource) -> BTreeSet<String> {
    let mut held = BTreeSet::new();
    let mut read: Vec<String> = Vec::new();
    let mut to_read = vec![name.to_owned()];
    while let Some(name) = to_read.pop() {
        if read.contains(&name) {
            continue;
        }
        for item in types.get(&name).into_iter().flatten() {
            held.extend(type_names_in(*item, parsed));
            to_read
                .extend(aliased_type(*item).and_then(|aliased| local_type_name(aliased, parsed)));
        }
        read.push(name);
    }
    let mut unresolved: Vec<String> = held.iter().cloned().collect();
    while let Some(name) = unresolved.pop() {
        let aliased = types
            .get(&name)
            .into_iter()
            .flatten()
            .copied()
            .filter_map(aliased_type);
        for stands_for in aliased.flat_map(|aliased| type_names_in(aliased, parsed)) {
            if held.insert(stands_for.clone()) {
                unresolved.push(stands_for);
            }
        }
    }
    held
}

/// What the declaration of an `impl` block's type says, for a type that is the module's own.
///
/// decision: a type is the module's own when it is written without a path, or with `self::`,
/// and either the module declares it or the block is not of a trait. Only a type of the crate
/// can have a block without a trait, so `impl Flags` is the file's type even when a macro
/// declares it and no fields can be read. `impl Show for Vec<u8>` is not: it stays named as
/// written, and a field holding a `Vec` does not refer to it.
/// decision: only the items of the block's own module are read. A type of the same name in
/// another inline module is a different type, and `impl wire::Socket` says the type is not this
/// module's.
fn separate_declaration<'tree>(
    class: Node<'tree>,
    modules: &mut BTreeMap<usize, ModuleTypes<'tree>>,
    parsed: &ParsedSource,
) -> Option<SeparateDeclaration> {
    let name = local_type_name(class.child_by_field_name(TYPE_FIELD)?, parsed)?;
    let module = class.parent()?;
    let types = modules
        .entry(module.id())
        .or_insert_with(|| module_types(module, parsed));
    let is_own = types.contains_key(&name) || class.child_by_field_name("trait").is_none();
    is_own.then(|| SeparateDeclaration {
        field_types: held_types(types, &name, parsed),
        name,
    })
}

/// For each `impl` block of a file, in order, the declared name of its type and the types that
/// type holds; `None` for a block whose type is not its module's own.
///
/// invariant: every `impl` block of one declared type has the same name, the single token a
/// field of that type is written with: `Group` for `impl<T> Group<T>` and `impl Show for &Group`.
/// invariant: the items of a module are listed once, however many blocks the module has.
pub fn separate_declarations(
    classes: &[Node],
    parsed: &ParsedSource,
) -> Vec<Option<SeparateDeclaration>> {
    let mut modules = BTreeMap::new();
    classes
        .iter()
        .map(|class| separate_declaration(*class, &mut modules, parsed))
        .collect()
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
    fn a_variant_s_name_a_field_s_name_and_a_foreign_path_are_not_types_held() {
        let unrelated = [
            "struct Occurrence { span: usize }\nenum Group { Occurrence, Closed }\nimpl Group {\n    fn size(&self) -> usize { 0 }\n}\n",
            "struct Occurrence { span: usize }\nstruct Group { Occurrence: usize, last: Option<std::io::Occurrence> }\nimpl Group {\n    fn size(&self) -> usize { 0 }\n}\n",
        ];
        for items in unrelated {
            assert_eq!(messages_with_occurrence(items).len(), 1, "{items}");
        }
        let own_module = "struct Occurrence { span: usize }\nstruct Group { last: Option<self::Occurrence> }\nimpl Group {\n    fn size(&self) -> usize { 0 }\n}\n";
        assert_eq!(messages_with_occurrence(own_module), Vec::<String>::new());
    }

    #[test]
    fn a_type_a_macro_declares_is_held_when_it_has_a_block_without_a_trait() {
        let flags = "struct Occurrence { span: usize, flags: Flags }\nbitflags! { struct Flags: u8 { const A = 1; } }\n";
        let inherent = format!("{flags}impl Flags {{\n    fn any(&self) -> bool {{ true }}\n}}\n");
        assert_eq!(messages_with_occurrence(&inherent), Vec::<String>::new());
        let of_a_trait =
            format!("{flags}impl Show for Flags {{\n    fn show(&self) -> usize {{ 0 }}\n}}\n");
        assert_eq!(messages_with_occurrence(&of_a_trait).len(), 1);
    }

    #[test]
    fn a_field_written_with_an_alias_holds_the_type_the_alias_stands_for() {
        let related = "struct Occurrence { span: usize }\ntype Place = Option<Occurrence>;\ntype Spot = Place;\nstruct Group { at: Spot }\nimpl Group {\n    fn size(&self) -> usize { 0 }\n}\n";
        assert_eq!(messages_with_occurrence(related), Vec::<String>::new());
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
