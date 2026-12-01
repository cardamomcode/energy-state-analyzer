// # Analyze
//
// Analysis is the host-independent document boundary. A host supplies source, a live parsed root, a
// language adapter, and options; this module builds positions, runs DetectorPipeline, reports a tree with
// parser errors through SyntaxErrors, and applies Suppressions to the complete ordered findings. AnalysisResult contains detached data that presentation
// can retain after the tree is released. See ParsedAnalysis.fs for ownership and boundary failures.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Analyze

open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.TreeSitter
open Energy.Core.Context
open Energy.Core.Config
open Energy.Core.DetectorPipeline

// Open every sibling analyzer module here because composing the full detector pipeline is this file's sole job.
//
// decision: Analyze.fs is the single detector composition point shared by the extension and CLI, so it
// must open every sibling module to wire them — the breadth is its job, not a name-resolution smell.
//esa-ignore: coherence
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

/// Failures that can occur while a host prepares or executes an analysis request.
///
/// The synchronous Core transformations remain total for a valid parsed tree. These cases make
/// failures at the file-system and tree-sitter boundaries explicit to the CLI and extension.
///
/// decision: represents boundary failures as data so hosts can choose an appropriate UI or exit
/// code without relying on a catch-all exception handler.
/// invariant: a failed analysis never produces a partial violation list.
type AnalysisError =
    | UnsupportedLanguage of filePath: string
    | ConfigurationFailed of message: string
    | SourceReadFailed of filePath: string * message: string
    | GrammarLoadFailed of languageId: string * message: string
    | ParseFailed of filePath: string * message: string
    | AnalysisFailed of filePath: string * message: string
    | ReportWriteFailed of filePath: string * message: string

/// Render an analysis error with its file or language identity for host logs and command failures.
let analysisErrorMessage error =
    match error with
    | UnsupportedLanguage filePath -> "Unsupported file type: " + filePath
    | ConfigurationFailed message -> message
    | SourceReadFailed(filePath, message) -> "Could not read " + filePath + ": " + message
    | GrammarLoadFailed(languageId, message) -> "Could not load " + languageId + " grammar: " + message
    | ParseFailed(filePath, message) -> "Could not parse " + filePath + ": " + message
    | AnalysisFailed(filePath, message) -> "Could not analyze " + filePath + ": " + message
    | ReportWriteFailed(filePath, message) -> "Could not write report " + filePath + ": " + message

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
