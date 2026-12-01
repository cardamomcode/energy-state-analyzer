// # Coherence
//
// Coherence evaluates file responsibility using a collected inventory of functions, classes, and imports.
// Large-function counts (by lines that carry code), function sprawl, class families, god-class diversity, and import signals
// contribute distinct findings. CoherenceCollection.fs owns membership, FunctionSprawl.fs the free-function
// check, and Config.fs the thresholds.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.Coherence

open Energy.Core
open Energy.Core.Config
open Energy.Core.Detectors.TestFile

// The "Utils/Helpers Sprawl" detector.
//
// Unlike every other detector here, coherence is a *whole-file* metric: it flags files that have lost
// their cohesion by having too many unrelated functions, too many large functions, or too many
// distinct imports — and its class-relatedness sub-check for OOP files. It has no per-line heatmap;
// each violation is anchored at the most directly actionable position (first function / first import /
// first large function) rather than line 0.

// Coherence thresholds are read from shared config rather than re-exported here, so there is one
// definition of every threshold value.
//
// decision: coherence thresholds live in Core.Config as the single source of truth; this detector
// reads every one from the CoherenceThresholds record passed to each check (ctx.Options.Coherence at
// the entry point, threaded down into the private checks) so it no longer re-exports a module-level
// copy. The function-count sprawl thresholds (utils/generic/high), the large-function line count and
// count bar, and the severity multiplier are all configured the same way as the import signals.

/// Node types that hold commentary in one grammar or another.
let private commentTypes =
    [ "comment"; "line_comment"; "block_comment"; "multiline_comment"; "xml_doc" ]
    |> List.map TreeSitter.NodeType

/// Recognize a comment or a documentation string: text a reader skips when following the code.
///
/// decision: a statement that is only a string literal is documentation. That is the Python docstring;
/// no supported language gives such a statement work to do.
let private isDocumentation (language: LanguageAdapter.LanguageAdapter) (node: TreeSitter.Node) : bool =
    let nodeType = Some(TreeSitter.nodeType node)

    let isBareString () =
        match TreeSitter.nodeNamedChildren node with
        | [ only ] -> language.NodeTypes.StringLiteral = Some(TreeSitter.nodeType only)
        | _ -> false

    List.contains (TreeSitter.nodeType node) commentTypes
    || nodeType = language.NodeTypes.Comment
    || (nodeType = language.NodeTypes.ExpressionStatement && isBareString ())

/// List the source rows that carry a token of code beneath a node.
let rec private codeRows (language: LanguageAdapter.LanguageAdapter) (node: TreeSitter.Node) : int list =
    if isDocumentation language node then
        []
    else
        match TreeSitter.nodeChildren node with
        | [] -> [ TreeSitter.nodeStartRow node .. TreeSitter.nodeEndRow node ]
        | children -> children |> List.collect (codeRows language)

/// Count the lines of a callable that carry code, from its anchor to the end of its body.
///
/// decision: blank lines, comments, and documentation strings are not counted. A six-line method under
/// a thirty-line docstring is not a large function, and counting raw span made a file of documented
/// methods read as sprawl and penalized documenting them. It also covers tree-sitter-fsharp attaching
/// the following binding's xml_doc block to the end of the previous declaration (guarded by the
/// DocCommentBoundary fixtures).
let private lineCount (language: LanguageAdapter.LanguageAdapter) (callable: LanguageAdapter.CallableView) : int =
    codeRows language callable.Anchor @ codeRows language callable.Body
    |> List.distinct
    |> List.length

/// Longest functions named in a large-function message.
let private maxFunctionsShown = 3

/// Name the longest functions with their line counts, longest first.
let private longestEvidence (sized: (LanguageAdapter.CallableView * int) list) : string =
    sized
    |> List.sortByDescending snd
    |> List.truncate maxFunctionsShown
    |> List.map (fun (callable, lines) -> sprintf "%s (%d)" (FunctionSprawl.displayName callable) lines)
    |> String.concat ", "

/// Flag files with too many large functions, regardless of total function count — a module with 30 small
/// functions is fine, one with 6 sprawling ones isn't. Anchored on the first large function in source order.
let private checkLargeFunctionSprawl
    (functions: LanguageAdapter.CallableView list)
    (thresholds: CoherenceThresholds)
    (language: LanguageAdapter.LanguageAdapter)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    let largeFunctions =
        functions
        |> List.map (fun callable -> callable, lineCount language callable)
        |> List.filter (fun (_, lines) -> lines > thresholds.LargeFunctionLines)

    if largeFunctions.Length <= thresholds.MaxLargeFunctions then
        None
    else
        let position =
            positions.toPosition (TreeSitter.nodeStartIndex (fst largeFunctions.[0]).Anchor)

        Some
            {
                Line = position.Line
                Column = position.Column
                Type = Violation.Coherence
                Severity =
                    if
                        float largeFunctions.Length >
                            float thresholds.MaxLargeFunctions * thresholds.LargeFunctionSeverityMultiplier
                    then
                        Violation.High
                    else
                        Violation.Medium
                Message =
                    sprintf
                        "%d functions exceed %d lines of code; the longest are %s. Large functions carry more complexity than function count alone suggests."
                        largeFunctions.Length
                        thresholds.LargeFunctionLines
                        (longestEvidence largeFunctions)
                Hotspots = []
            }

/// Recognize `use super::*`, the import a Rust inline test module opens its parent with.
let private opensParentModule (site: CoherenceCollection.ImportSite) : bool =
    site.Info.Kind = LanguageAdapter.Wildcard && site.Info.Source = "super"

/// Judge a file's imports, and those of its Rust inline test modules as a separate group.
///
/// decision: an inline test module is a test file written inside a production file. Its imports are
/// not part of the production code's dependency surface, so they are judged on their own, as a test
/// file's are. `use super::*` there is how a test module reaches the code it tests and is not scope
/// pollution.
///
/// decision: type-only imports count by default, because a reader still has to know every module a file
/// names. A project whose own lint already caps runtime imports can opt out so the two counts agree.
let private importFindings (ctx: Context.AnalysisContext) (imports: CoherenceCollection.ImportSite list) =
    let testImports, productionImports =
        imports
        |> List.filter (fun site -> ctx.Options.Coherence.CountTypeOnlyImports || not site.TypeOnly)
        |> List.partition (fun site -> isRustInlineTestCode ctx.Language site.Node)

    [ productionImports; testImports |> List.filter (opensParentModule >> not) ]
    |> List.collect (fun sites -> ImportCoherence.check sites ctx.Language ctx.Positions ctx.Options.Coherence)

/// Judge a production file's functions and classes, leaving Rust inline test code out.
///
/// decision: inline test code gets the same allowance as a test file. Long test functions and helper
/// types beside the tests are how tests are written; they say nothing about the production file's
/// responsibility. The per-function detectors still see every test function.
let private responsibilityFindings (ctx: Context.AnalysisContext) (collected: CoherenceCollection.Collected) =
    let inTests = isRustInlineTestCode ctx.Language

    let functions =
        collected.FreeFunctions
        |> List.filter (fun callable -> not (inTests callable.Anchor))

    let classes = collected.Classes |> List.filter (fun cls -> not (inTests cls.Node))

    // decision: the large-function check considers both free-standing functions and class methods; the
    // function-count sprawl check considers only free-standing ones.
    let allFunctions =
        functions @ (classes |> List.collect (fun cls -> List.ofSeq cls.Methods))

    [
        FunctionSprawl.check functions ctx.FileName ctx.Options.Coherence ctx.Language ctx.Positions
        checkLargeFunctionSprawl allFunctions ctx.Options.Coherence ctx.Language ctx.Positions
        ClassRelatedness.checkClassRelatedness
            classes
            ctx.Options.Coherence.SingleDomainNameShare
            ctx.Language
            ctx.Positions
        // God-class is the class-level counterpart: one type whose methods span too many unrelated
        // domains (as opposed to checkClassRelatedness, which is several unrelated types per file).
        ClassRelatedness.checkGodClass
            classes
            {
                Language = ctx.Language
                Thresholds = ctx.Options.Coherence
                Positions = ctx.Positions
            }
    ]
    |> List.choose id

/// The "Utils/Helpers Sprawl" detector. Methods are grouped by enclosing class (see
/// CoherenceCollection), so the function-count sprawl check only sees free-standing functions; class
/// methods are judged separately by checkClassRelatedness.
let analyzeFileCoherence (ctx: Context.AnalysisContext) : Context.AnalysisContext =
    let collected = CoherenceCollection.collect ctx.Tree ctx.Language ctx.FileName

    // decision: a test file is judged on its imports only. Many long test functions, a helper class
    // beside a test class, and a test class with many methods are how tests are written, not signs
    // that the file has lost its single responsibility.
    let findings =
        importFindings ctx collected.Imports
        @ (if isTestFile ctx.FileName then
               []
           else
               responsibilityFindings ctx collected)

    Context.addViolations findings ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Context.Detector =
    {
        Name = "coherence"
        IsEnabled = fun options -> options.Coherence.Enabled
        Run = analyzeFileCoherence
    }
