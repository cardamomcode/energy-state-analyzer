// # MagicNumber
//
// Numeric-literal analysis identifies unnamed values outside recognized structural and constant contexts.
// Adapter normalization, exact allowlists, default parameters, subscripts, and test policy determine
// exemptions before low-severity findings are emitted. A literal is evaluated once without descending into
// token fragments; unparseable numeric text is ignored.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.MagicNumber

open System

open Energy.Core.TreeSitter
open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.Context
open Energy.Core.Detectors.TestFile

// Read magic-number options from the shared config rather than re-exporting a module-level copy.
//
// decision: magic-number options live in Core.Config as the single source of truth; this detector
// reads them from ctx.Options so it no longer re-exports a module-level copy.

/// The "Magic Number" detector exempts the small set of structural idioms where a literal is
/// self-explanatory, while keeping significant values outside named bindings visible.
let private isNodeType (expected: NodeType option) (node: Node) : bool =
    expected |> Option.exists ((=) (nodeType node))

/// Distinguish module bindings from grammar containers nested within a callable.
let private hasEnclosingCallable (language: LanguageAdapter) (node: Node) : bool =
    /// Walk parents until a callable boundary is found or the root proves no enclosing callable exists.
    let rec loop current =
        match nodeParent current with
        | Some parent when language.GetCallableViews parent |> List.isEmpty |> not -> true
        | Some parent -> loop parent
        | None -> false

    loop node

/// Exempt named constants without extending that exemption into a callable's runtime body.
let private isInConstantContext (language: LanguageAdapter) (node: Node) : bool =
    /// Walk ancestors for constant context, stopping before treating a callable body as a module
    /// binding.
    let rec loop current =
        match nodeParent current with
        | None -> false
        | Some parent when language.GetCallableViews parent |> List.isEmpty |> not ->
            // decision: a module-bound arrow or function expression names the callable, not the
            // literals computed when its body runs; every normalized callable stops this lookup.
            // decision: an F# function definition shares its assignment-shaped node with a value
            // binding, so a literal in its body is computed logic rather than a named constant.
            false
        | Some parent when language.IsExplicitConstant parent -> true
        | Some parent when isNodeType language.NodeTypes.Assignment parent ->
            let grandparent =
                match nodeParent parent with
                | Some expression when isNodeType language.NodeTypes.ExpressionStatement expression ->
                    nodeParent expression
                | other -> other

            match grandparent with
            | Some moduleNode when isNodeType language.NodeTypes.Module moduleNode ->
                not (hasEnclosingCallable language parent)
            | Some exportNode when isNodeType language.NodeTypes.ExportStatement exportNode ->
                nodeParent exportNode |> Option.exists (isNodeType language.NodeTypes.Module)
            | _ -> loop parent
        | Some parent -> loop parent

    loop node

/// Apply a unary minus when the literal's parent has exactly the sign and value children; otherwise
/// preserve the parsed numeric value.
let private signedValue (node: Node) (rawValue: float) : float =
    match nodeParent node with
    | Some parent ->
        match nodeChildren parent with
        | sign :: _ :: [] when nodeText sign = "-" -> -rawValue
        | _ -> rawValue
    | None -> rawValue

/// Traverse numeric literals once, skipping excluded Rust test modules. Parse normalized text as a float,
/// then exempt allowlisted, structural, named-constant, subscript, and default-parameter values;
/// unparseable literals are ignored. Remaining literals produce low findings.
let private analyzeEnabledMagicNumbers (ctx: AnalysisContext) : AnalysisContext =
    /// Recognize either configured integer or floating literal syntax.
    let isLiteral node =
        isNodeType ctx.Language.NodeTypes.IntegerLiteral node
        || isNodeType ctx.Language.NodeTypes.FloatLiteral node

    /// Skip excluded test subtrees; evaluate a numeric literal once, otherwise recurse into its
    /// children.
    let rec traverse (node: Node) : EnergyViolation list =
        if
            not ctx.Options.MagicNumber.IncludeTestFiles
            && isRustTestModule ctx.Language node
        then
            []
        elif isLiteral node then
            // decision: parses every numeric literal as float because TypeScript uses one node
            // type for integers and floats; parsing as int would turn 1.08 into allowlisted 1.
            match Double.TryParse(ctx.Language.NumericLiteralText node) with
            | true, rawValue ->
                let value = signedValue node rawValue

                let isExempt =
                    List.contains value ctx.Options.MagicNumber.Allowlist
                    || ctx.Language.IsStructuralNumber node
                    || isInConstantContext ctx.Language node
                    || (nodeParent node
                        |> Option.exists (fun parent -> List.contains (nodeType parent) ctx.Language.SubscriptNodeTypes))
                    || ctx.Language.IsDefaultParameterValue node

                if isExempt then
                    []
                else
                    let position = ctx.Positions.toPosition (nodeStartIndex node)

                    [
                        {
                            Line = position.Line
                            Column = position.Column
                            Type = Magic
                            Severity = Low
                            Message =
                                sprintf "Magic number: %s. Consider extracting to a named constant." (nodeText node)
                            Hotspots = []
                        }
                    ]
            | false, _ -> []
        // A literal's children are fragments of the same value in some grammars, not separate
        // values; never descend after evaluating one.
        else
            nodeChildren node |> List.collect traverse

    let findings = traverse ctx.Tree
    addViolations findings ctx

/// Analyze magic numbers when the test-file policy permits this filename; otherwise return the original
/// context. The pipeline decides whether the detector runs at all through `IsEnabled`.
let analyzeMagicNumbers (ctx: AnalysisContext) : AnalysisContext =
    if not ctx.Options.MagicNumber.IncludeTestFiles && isTestFile ctx.FileName then
        ctx
    else
        analyzeEnabledMagicNumbers ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Detector =
    {
        Name = "magicNumber"
        IsEnabled = fun options -> options.MagicNumber.Enabled
        Run = analyzeMagicNumbers
    }
