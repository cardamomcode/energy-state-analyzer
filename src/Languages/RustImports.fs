// # RustImports
//
// Rust use trees normalize into dependency sources and local bindings while retaining aliases, nested
// groups, and wildcard scope. Visibility-marked imports can be re-exports only in a declarative module.
// Rust.fs supplies these records to shared import-coherence analysis without resolving modules.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.RustImports

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Preserve a simple imported name and its lexical binding.
let private simpleImport prefix item =
    let name = nodeText item
    let source = if prefix = "" then name else prefix

    [
        {
            Kind = Module
            Source = source
            Bindings =
                [
                    {
                        ImportedName = name
                        LocalName = name
                    }
                ]
        }
    ]

/// Preserve the original path and the name introduced by `as`.
let private aliasImport prefix item =
    match nodeField "path" item, nodeField "alias" item with
    | Some path, Some alias ->
        let source = if prefix = "" then nodeText path else prefix

        [
            {
                Kind = Members
                Source = source
                Bindings =
                    [
                        {
                            ImportedName = nodeText path
                            LocalName = nodeText alias
                        }
                    ]
            }
        ]
    | _ -> []

/// Attribute a single explicitly imported member to its containing module.
let private memberImport prefix item =
    match nodeField "path" item, nodeField "name" item with
    | Some path, Some name ->
        let source =
            if prefix = "" then
                nodeText path
            else
                prefix + "::" + nodeText path

        let importedName = nodeText name

        [
            {
                Kind = Members
                Source = source
                Bindings =
                    [
                        {
                            ImportedName = importedName
                            LocalName = importedName
                        }
                    ]
            }
        ]
    | _ -> []

/// Join a nested use-tree path onto the path of the group that contains it.
let private qualify prefix path =
    if prefix = "" then path else prefix + "::" + path

/// Retain wildcard scope pollution with its complete source path.
let private wildcardImport prefix item =
    let source =
        nodeNamedChildren item
        |> List.tryHead
        |> Option.map (nodeText >> qualify prefix)
        |> Option.defaultValue prefix

    [
        {
            Kind = Wildcard
            Source = source
            Bindings = []
        }
    ]

/// Descend through a Rust `use` tree without losing nested aliases or wildcards.
let rec private readUseTree prefix item =
    match nodeType item with
    | NodeType "scoped_use_list" -> scopedImport prefix item
    | NodeType "use_list" -> nodeNamedChildren item |> List.collect (readUseTree prefix)
    | NodeType "use_as_clause" -> aliasImport prefix item
    | NodeType "scoped_identifier" -> memberImport prefix item
    | NodeType "use_wildcard" -> wildcardImport prefix item
    | _ -> simpleImport prefix item

/// Keep a grouped `use path::{A, B}` as one dependency source with its member bindings.
///
/// decision: the dependency-breadth metric counts the group source once, while a nested
/// wildcard still carries scope-pollution evidence.
///
/// decision: a name reached through a nested path keeps that path in its imported name, so
/// `use a::{b::{X, Y}, c::Z}` binds `b::X`, `b::Y` and `c::Z` from `a`. Member fan-out can then
/// attribute each name to the module that supplies it instead of reading one tidy tree as a wide
/// import from a root that exports none of them.
and private scopedImport prefix item =
    let source =
        nodeField "path" item
        |> Option.map (nodeText >> qualify prefix)
        |> Option.defaultValue prefix

    let members =
        nodeField "list" item
        |> Option.map nodeNamedChildren
        |> Option.defaultValue []
        |> List.collect (readUseTree source)

    let kind =
        if members |> List.exists (fun info -> info.Kind = Wildcard) then
            Wildcard
        elif members.IsEmpty then
            Module
        else
            Members

    /// Spell a member's bindings relative to this group's source.
    let relativeBindings (info: ImportInfo) =
        if info.Source.StartsWith(source + "::", System.StringComparison.Ordinal) then
            let nestedPath = info.Source.Substring(source.Length + 2)

            info.Bindings
            |> List.map (fun binding ->
                { binding with
                    ImportedName = nestedPath + "::" + binding.ImportedName
                })
        else
            info.Bindings

    [
        {
            Kind = kind
            Source = source
            Bindings = members |> List.collect relativeBindings
        }
    ]

/// Read a Rust `use` declaration as dependency sources and imported local names.
let importInfo node =
    nodeField "argument" node
    |> Option.map (readUseTree "")
    |> Option.defaultValue []

/// Treat a visibility-marked use in a declarative module as a re-export.
///
/// decision: classify syntax instead of exempting mod.rs by name, so private uses in mod.rs and
/// public uses alongside implementation work still contribute to coherence.
let isReExport (_fileName: string) node =
    /// Accept declarations that only wire a module facade, excluding locally implemented work.
    let isFacadeItem item =
        match nodeType item with
        | NodeType "mod_item" -> nodeField "body" item |> Option.isNone
        | kind ->
            List.contains
                kind
                [
                    NodeType "use_declaration"
                    NodeType "line_comment"
                    NodeType "block_comment"
                    NodeType "attribute_item"
                    NodeType "inner_attribute_item"
                ]

    match nodeParent node with
    | Some parent when nodeType parent = NodeType "source_file" ->
        (nodeChildren node
         |> List.exists (fun child -> nodeType child = NodeType "visibility_modifier"))
        && (nodeNamedChildren parent |> List.forall isFacadeItem)
    | _ -> false
