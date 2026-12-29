//! # Structure
//!
//! The grammar-neutral vocabulary for a file's structure: what role a callable plays, and what an
//! import statement brings in. The coherence detector reads these; adapters produce them.

/// The syntax that directly owns the binding of an anonymous callable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnonymousBindingScope {
    Module,
    ClassMember,
}

/// The role a callable plays, whatever syntax spells it.
///
/// decision: the role is separate from the node kind, because one lambda form can be a file
/// responsibility, a class member, or an inline callback depending on what it is bound to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallableRole {
    NamedDefinition,
    /// An anonymous callable assigned directly to a name in a module or a class body.
    BoundAnonymous(AnonymousBindingScope),
    /// A callback, a returned closure, or a callable bound inside a function.
    InlineAnonymous,
}

/// What an import makes visible: a module to qualify names with, selected members, every name of
/// a scope, an opened lexical scope, or a textual header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Module,
    Members,
    Wildcard,
    ScopeOpen,
    Header,
}

/// One imported name and the local name it is bound to; the two differ under an alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportBinding {
    pub imported_name: String,
    pub local_name: String,
    /// The module that supplies the name when it is not the import's source: a Rust use tree
    /// that reaches the name through a nested path (`b::X` from `a`) names `a::b`. `None` means
    /// the source.
    pub supplier: Option<String>,
}

impl ImportBinding {
    /// The module that supplies the name, given the source of the import that binds it.
    pub fn supplying_module<'a>(&'a self, source: &'a str) -> &'a str {
        self.supplier.as_deref().unwrap_or(source)
    }
}

/// One import as written: where it draws from, what kind it is, and the names it binds.
///
/// invariant: this records syntax. The source is not resolved to a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportInfo {
    pub kind: ImportKind,
    pub source: String,
    pub bindings: Vec<ImportBinding>,
}

/// What the declaration of a class's type says about the class, in a language that writes the
/// declaration apart from the class node: a Rust struct beside its `impl` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeparateDeclaration {
    /// The name the type is declared with, which a field of that type is written with.
    pub name: String,
    /// The types the declaration holds in its fields and variants, by name.
    pub field_types: std::collections::BTreeSet<String>,
}

/// A type of a file, as what is written in the file belongs to it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum WrittenType {
    /// The type one node defines, by the node's id.
    Node(usize),
    /// A type that several places in a file write parts of, by its name with the namespaces and
    /// types around it: `ns::Store`.
    Path(String),
}

/// The characters that open and close generic type arguments, such as `[` and `]` in Python.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenericBrackets {
    pub open: &'static str,
    pub close: &'static str,
}
