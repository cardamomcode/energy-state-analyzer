// # AnalysisError
//
// The failures a host can meet while preparing or running an analysis, as data. It stands apart from the
// analyzer pipeline so a host that analyzes by other means, as the extension does through its analysis
// modules, reports failures in the same terms without loading the pipeline.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.AnalysisError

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
