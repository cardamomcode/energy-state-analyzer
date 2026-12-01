// # Coherence
//
// Coherence evaluates file responsibility using a collected inventory of functions, classes, and imports.
// Large-function counts, function sprawl, class families, god-class diversity, and import signals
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

/// Count a callable's source lines from its anchor to the end of its body.
///
/// decision: tree-sitter-fsharp attaches the FOLLOWING binding's xml_doc block to the end of the
/// previous declaration_expression, so the raw body end row counts another function's doc comment
/// as this function's lines — adding doc lines above one function used to resize its neighbor and
/// push it across the large-function threshold (guarded by the DocCommentBoundary fixtures).
/// Skip trailing documentation nodes when locating the body's last line.
let private lineCount (callable: LanguageAdapter.CallableView) : int =
    let lastCodeChild =
        TreeSitter.nodeChildren callable.Body
        |> List.rev
        |> List.tryFind (fun c -> TreeSitter.nodeType c <> TreeSitter.NodeType "xml_doc")

    let bodyEndRow =
        match lastCodeChild with
        | Some child -> TreeSitter.nodeEndRow child
        | None -> TreeSitter.nodeEndRow callable.Body

    bodyEndRow - TreeSitter.nodeStartRow callable.Anchor + 1

/// Longest functions named in a large-function message.
let private maxFunctionsShown = 3

/// Name the longest functions with their line counts, longest first.
let private longestEvidence (largeFunctions: LanguageAdapter.CallableView list) : string =
    largeFunctions
    |> List.sortByDescending lineCount
    |> List.truncate maxFunctionsShown
    |> List.map (fun callable -> sprintf "%s (%d)" (FunctionSprawl.displayName callable) (lineCount callable))
    |> String.concat ", "

/// Flag files with too many large functions, regardless of total function count — a module with 30 small
/// functions is fine, one with 6 sprawling ones isn't. Anchored on the first large function in source order.
let private checkLargeFunctionSprawl
    (functions: LanguageAdapter.CallableView list)
    (thresholds: CoherenceThresholds)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    let largeFunctions =
        functions
        |> List.filter (fun fn -> lineCount fn > thresholds.LargeFunctionLines)

    if largeFunctions.Length <= thresholds.MaxLargeFunctions then
        None
    else
        let position =
            positions.toPosition (TreeSitter.nodeStartIndex largeFunctions.[0].Anchor)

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
                        "%d functions exceed %d lines; the longest are %s. Large functions carry more complexity than function count alone suggests."
                        largeFunctions.Length
                        thresholds.LargeFunctionLines
                        (longestEvidence largeFunctions)
                Hotspots = []
            }

/// The "Utils/Helpers Sprawl" detector. Methods are grouped by enclosing class (see
/// collectFunctionsClassesAndImports), so the function-count sprawl check only sees free-standing
/// functions; class methods are judged separately by checkClassRelatedness.
let analyzeFileCoherence (ctx: Context.AnalysisContext) : Context.AnalysisContext =
    let collected = CoherenceCollection.collect ctx.Tree ctx.Language ctx.FileName
    let FreeFunctions = collected.FreeFunctions

    let countedFunctions =
        FreeFunctions
        |> List.filter (fun callable -> not (isRustTestCode ctx.Language ctx.FileName callable.Anchor))

    let Classes = collected.Classes
    // decision: the large-function check considers both free-standing functions and class methods; the
    // function-count sprawl check considers only free-standing ones.
    let allFunctions =
        FreeFunctions @ (Classes |> List.collect (fun c -> List.ofSeq c.Methods))

    let functionCountFinding =
        FunctionSprawl.check countedFunctions ctx.FileName ctx.Options.Coherence ctx.Language ctx.Positions

    // decision: type-only imports count by default, because a reader still has to know every module a file
    // names. A project whose own lint already caps runtime imports can opt out so the two counts agree.
    let countedImports =
        if ctx.Options.Coherence.CountTypeOnlyImports then
            collected.Imports
        else
            collected.Imports |> List.filter (fun site -> not site.TypeOnly)

    let importFindings =
        ImportCoherence.check countedImports ctx.Language ctx.Positions ctx.Options.Coherence

    // decision: a test file is judged on its imports only. Many long test functions, a helper class
    // beside a test class, and a test class with many methods are how tests are written, not signs
    // that the file has lost its single responsibility.
    let findings =
        if isTestFile ctx.FileName then
            importFindings
        else
            importFindings
            @ ([
                functionCountFinding
                checkLargeFunctionSprawl allFunctions ctx.Options.Coherence ctx.Positions
                ClassRelatedness.checkClassRelatedness
                    Classes
                    ctx.Options.Coherence.SingleDomainNameShare
                    ctx.Language
                    ctx.Positions
                // God-class is the class-level counterpart: one type whose methods span too many unrelated
                // domains (as opposed to checkClassRelatedness, which is several unrelated types per file).
                ClassRelatedness.checkGodClass
                    Classes
                    {
                        Language = ctx.Language
                        Thresholds = ctx.Options.Coherence
                        Positions = ctx.Positions
                    }
               ]
               |> List.choose id)

    Context.addViolations findings ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Context.Detector =
    {
        Name = "coherence"
        Run = analyzeFileCoherence
    }
