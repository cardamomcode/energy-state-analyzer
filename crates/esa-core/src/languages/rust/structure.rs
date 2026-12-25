//! # Rust structure
//!
//! What the coherence checks take as a class in Rust: an `impl` block, named by the type it
//! implements, together with that type's declaration.

use esa_grammars::{Node, ParsedSource};

use crate::traversal::named_children;

pub const IMPL_ITEM: &str = "impl_item";
const GENERIC_TYPE: &str = "generic_type";
const SCOPED_TYPE_IDENTIFIER: &str = "scoped_type_identifier";
/// The items that declare a type an `impl` block can implement.
const TYPE_DECLARATION_KINDS: [&str; 3] = ["struct_item", "enum_item", "union_item"];

/// The name of the type an `impl` block implements, without generic arguments and without a
/// path: `Group` for `impl<T> Group<T>` and for `impl fmt::Display for shapes::Group`. Any other
/// type, such as a reference or a tuple, is named by its text.
///
/// invariant: the name is the single token a declaration or another type's field would write, so
/// every `impl` block of one type has the same name and a reference to the type matches it.
pub fn class_name(node: Node, parsed: &ParsedSource) -> Option<String> {
    let implemented = node.child_by_field_name("type")?;
    let unapplied = match implemented.kind() {
        GENERIC_TYPE => implemented.child_by_field_name("type"),
        _ => None,
    }
    .unwrap_or(implemented);
    let named = match unapplied.kind() {
        SCOPED_TYPE_IDENTIFIER => unapplied.child_by_field_name("name"),
        _ => None,
    }
    .unwrap_or(unapplied);
    Some(parsed.text_of(named))
}

/// The struct, enum, or union an `impl` block implements, when it is declared beside the block.
///
/// decision: only the items of the block's own module are searched. A type of the same name in
/// another inline module is a different type, and an `impl` is written beside its type.
pub fn class_declaration<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<Node<'tree>> {
    let name = class_name(node, parsed)?;
    named_children(node.parent()?).into_iter().find(|item| {
        TYPE_DECLARATION_KINDS.contains(&item.kind())
            && item
                .child_by_field_name("name")
                .is_some_and(|declared| parsed.text_of(declared) == name)
    })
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

    #[test]
    fn a_generic_or_qualified_type_is_named_without_arguments_or_path() {
        let source = "struct Occurrence { span: usize }\nstruct Group<T> { copies: Vec<T> }\nimpl Occurrence {\n    fn start(&self) -> usize { self.span }\n}\nimpl<T> Group<T> {\n    fn size(&self) -> usize { self.copies.len() }\n}\nimpl std::fmt::Debug for self::Group<u8> {\n    fn fmt(&self) -> usize { 0 }\n}\n";
        let reported: Vec<String> = rust_findings(coherence, source, &Options::default())
            .into_iter()
            .map(|finding| finding.message)
            .collect();
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("3 classes in one file split into 2 unrelated groups: {Group, Group} vs {Occurrence}."),
            "{}",
            reported[0]
        );
    }
}
