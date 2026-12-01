// # CoherenceCollection
//
// The coherence walk collects normalized callables, imports, and classes with their enclosing ownership.
// Free-function responsibility counts remain distinct from class methods, nested closures, and test-only
// Rust code. Coherence.fs consumes this inventory for file-level checks, while ClassRelatedness.fs uses
// class membership and signature evidence.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.CoherenceCollection

open Energy.Core.Detectors

/// One normalized import and the statement that wrote it, so a finding can point at that statement.
type ImportSite =
    {
        Info: LanguageAdapter.ImportInfo
        Node: TreeSitter.Node
        // The statement only names types, so compilation erases it.
        TypeOnly: bool
    }

/// Functions, classes, and imports collected for whole-file coherence scoring.
///
/// decision: methods are grouped by their nearest enclosing class instead of entering the free-function
/// list because a class is already a responsibility boundary judged by class-relatedness and god-class.
type Collected =
    {
        FreeFunctions: LanguageAdapter.CallableView list
        Classes: ClassRelatedness.ClassInfo list
        Imports: ImportSite list
    }

/// Report whether a node is an import statement in the current language.
let private isImportNode (language: LanguageAdapter.LanguageAdapter) (node: TreeSitter.Node) : bool =
    // decision: requires a named-node type match because Kotlin's anonymous `import` keyword token
    // has the same literal type as its enclosing named import rule.
    let nodeType = TreeSitter.nodeType node

    language.NodeTypes.ImportStatement |> Option.exists ((=) nodeType)
    || language.NodeTypes.ImportFromStatement |> Option.exists ((=) nodeType)
    || List.contains nodeType language.NodeTypes.AdditionalImportTypes

/// Empty collection state for a subtree with no coherence signals.
let private empty: Collected =
    {
        FreeFunctions = []
        Classes = []
        Imports = []
    }

/// Merge sibling subtree results while preserving source order.
let private merge (left: Collected) (right: Collected) : Collected =
    {
        FreeFunctions = left.FreeFunctions @ right.FreeFunctions
        Classes = left.Classes @ right.Classes
        Imports = left.Imports @ right.Imports
    }

/// Add a direct module responsibility to the free-function collection.
let private collectFree (callable: LanguageAdapter.CallableView) : Collected =
    { empty with
        FreeFunctions = [ callable ]
    }

/// Add a direct class responsibility when the language models its enclosing class.
let private collectClass
    (enclosingClass: ClassRelatedness.ClassInfo option)
    (callable: LanguageAdapter.CallableView)
    : Collected =
    match enclosingClass with
    | Some cls ->
        cls.Methods.Add(callable)
        empty
    | None -> empty

/// Route one callable to the responsibility boundary selected by its normalized role.
///
/// decision: only named definitions and direct module/class bindings participate in coherence;
/// callbacks, returned closures, and function-local callable variables remain implementation detail.
let private collectCallable enclosingClass (callable: LanguageAdapter.CallableView) =
    match callable.Role, enclosingClass with
    | LanguageAdapter.NamedDefinition, Some _ -> collectClass enclosingClass callable
    | LanguageAdapter.NamedDefinition, None -> collectFree callable
    | LanguageAdapter.BoundAnonymous LanguageAdapter.ModuleBinding, _ -> collectFree callable
    | LanguageAdapter.BoundAnonymous LanguageAdapter.ClassMemberBinding, _ -> collectClass enclosingClass callable
    | LanguageAdapter.InlineAnonymous, _ -> empty

/// Create class collection state when the current node establishes a modeled class boundary.
let private classAt (language: LanguageAdapter.LanguageAdapter) (node: TreeSitter.Node) =
    if language.IsClassDefinition node then
        let classInfo: ClassRelatedness.ClassInfo =
            {
                Name = language.GetClassName node
                Node = node
                BaseNames = language.GetBaseClassNames node
                Methods = ResizeArray<LanguageAdapter.CallableView>()
            }

        Some classInfo
    else
        None

/// Preserve an import's parsed source or fall back to its complete syntax text.
let private normalizeImportSource (node: TreeSitter.Node) (importInfo: LanguageAdapter.ImportInfo) =
    if System.String.IsNullOrEmpty importInfo.Source then
        { importInfo with
            Source = TreeSitter.nodeText node
        }
    else
        importInfo

/// Collect the class or import established by the current syntax node.
///
/// decision: re-exports are left out because they supply no implementation work to the file; counting
/// them would grade a facade as coupling. Type-only imports are kept and marked, because the names they
/// bring still enter the file's vocabulary; whether they count is project policy, applied by the detector.
let private collectStructure language fileName node currentClass : Collected =
    match currentClass with
    | Some cls -> { empty with Classes = [ cls ] }
    | None when isImportNode language node && language.IsReExport fileName node -> empty
    | None when isImportNode language node ->
        let typeOnly = language.IsTypeOnlyImport node

        { empty with
            Imports =
                language.ImportInfo node
                |> List.map (fun info ->
                    {
                        Info = normalizeImportSource node info
                        Node = node
                        TypeOnly = typeOnly
                    })
        }
    | None -> empty

/// The context a node is collected in: its nearest enclosing class, and whether a callable encloses it.
type private Scope =
    {
        Class: ClassRelatedness.ClassInfo option
        InsideCallable: bool
    }

/// Collect a subtree's coherence responsibilities and structural signals, counting each node exactly once.
///
/// invariant: a class replaces inherited class context for its subtree, so its methods never leak
/// into FreeFunctions, and a nested class owns its own methods rather than lending them to the outer one.
///
/// decision: a named function defined inside another callable is that callable's implementation
/// detail, like a closure or a function-local lambda, so it adds no file or class responsibility.
/// A class defined inside a callable starts a fresh boundary and its methods still count.
let rec private traverse language fileName node (scope: Scope) : Collected =
    let currentClass = classAt language node
    let views = language.GetCallableViews node

    let ownCallables =
        if scope.InsideCallable then
            []
        else
            views |> List.map (collectCallable scope.Class)

    let own =
        ownCallables
        |> List.fold merge (collectStructure language fileName node currentClass)

    let childScope =
        match currentClass with
        | Some _ ->
            {
                Class = currentClass
                InsideCallable = false
            }
        | None ->
            { scope with
                InsideCallable = scope.InsideCallable || not views.IsEmpty
            }

    TreeSitter.nodeChildren node
    |> List.map (fun child -> traverse language fileName child childScope)
    |> List.fold merge own

/// Collect all inputs needed by file-coherence scoring from one parsed syntax tree.
let collect (tree: TreeSitter.Node) (language: LanguageAdapter.LanguageAdapter) (fileName: string) : Collected =
    traverse language fileName tree { Class = None; InsideCallable = false }
