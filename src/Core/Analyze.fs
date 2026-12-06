// # Analyze
//
// Analysis is the host-independent document boundary. A host supplies source, a live parsed root, a
// language adapter, and options; this module builds positions, runs DetectorPipeline, reports a tree with
// parser errors through SyntaxErrors, and applies Suppressions to the complete ordered findings. AnalysisResult contains detached data that presentation
// can retain after the tree is released. See ParsedAnalysis.fs for ownership and boundary failures.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Analyze

// decision: Analyze.fs is the single detector composition point shared by the extension and CLI.
//
// Composing the full pipeline means opening every sibling analyzer module, so the import-breadth
// finding is suppressed for this file.
//esa-ignore: coherence
open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.TreeSitter
open Energy.Core.Context
open Energy.Core.Config
open Energy.Core.DetectorPipeline

open Energy.Core.Suppressions

/// Threshold options accepted by both hosts; this alias retains the analyzer-facing API name.
type AnalyzeThresholds = AnalyzeOptions

/// Default thresholds shared with Core.Config when a caller supplies no overrides.
let defaultThresholds = defaultAnalyzeOptions

/// Everything the synchronous analyzer needs after a host has parsed a document.
///
/// The parser and file-system adapters deliberately stay outside this input: Core transforms
/// already-available source and syntax data without knowing whether it came from VS Code or Node.
type AnalysisInput =
    {
        Source: string
        Tree: Node
        Language: LanguageAdapter
        FileName: string
    }

/// The value produced by the host-independent analyzer pipeline.
type AnalysisResult = { Violations: EnergyViolation list }

/// Apply source directives after detection, retaining unsuppressed findings and appending invalid or stale
/// directive notes.
let private applySuppressionStage (ctx: AnalysisContext) (violations: EnergyViolation list) =
    let suppressed =
        applySuppressionsWhere (Energy.Core.RuleSelection.isRuleEnabled ctx.Options) violations ctx.Source

    suppressed.Violations @ suppressed.SuppressionNotes

/// Run enabled detectors, restore forward finding order, lead with any syntax-error finding, and apply
/// suppressions once to the complete result.
///
/// decision: the syntax-error finding is not a toggleable detector stage. It qualifies every other
/// finding in the file, so it is always produced and can only be silenced by a reasoned `esa-ignore`.
let runPipeline (ctx: AnalysisContext) : EnergyViolation list =
    let completed = ctx |> detectorPipeline

    Energy.Core.SyntaxErrors.syntaxErrorFindings ctx.Tree
    @ List.rev completed.Violations
    |> applySuppressionStage completed

/// Create a fresh document context with an offset lookup and no findings; the caller retains ownership of
/// the live tree.
let private createContext (options: AnalyzeOptions) (input: AnalysisInput) : AnalysisContext =
    {
        Source = input.Source
        Tree = input.Tree
        Positions = createPositionLookup input.Source
        Language = input.Language
        FileName = input.FileName
        Options = options
        Violations = []
    }

/// Wrap the final detached findings as the host-facing analysis result.
let private toResult violations : AnalysisResult = { Violations = violations }

/// Analyze a parsed document with the default detector thresholds.
///
/// decision: exposes the analyzer as a data transformation pipeline, so parsing, error handling,
/// and presentation remain host adapters instead of becoming dependencies of Core.
/// invariant: detector ordering and suppression application remain stable across host adapters.
let analyze (input: AnalysisInput) : AnalysisResult =
    input |> createContext defaultAnalyzeOptions |> runPipeline |> toResult

/// Analyze a parsed document with caller-supplied detector thresholds.
let analyzeWith (thresholds: AnalyzeThresholds) (input: AnalysisInput) : AnalysisResult =
    input |> createContext thresholds |> runPipeline |> toResult
