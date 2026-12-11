// # Analysis
//
// Editor analysis reads document text and resource-scoped configuration, applies workspace ignore policy,
// and delegates parsing and detection to the language's analysis module. Standalone documents have no workspace ignore file.
// Typed failures are logged and become empty findings so the composition root clears stale presentation;
// lower-level source APIs retain Result errors.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.Analysis

open Fable.Core.JS

open Energy.Core.AnalysisError
open Energy.Core.Esaignore
open Energy.Core.Paths
open Energy.Extension.Configuration
open Energy.Extension.ModuleAnalysis
open Energy.Extension.Vscode.Document
open Energy.Extension.Vscode.Host

/// Log a contextual message and the formatted typed analysis failure to the extension console.
let private logError (message: string) (analysisError: AnalysisError) : unit =
    console.error (message, analysisErrorMessage analysisError)

/// A standalone document has no project root from which an .esaignore can be read, so it is
/// intentionally never ignored. includeFixtures is an editor-only override; scans always honor it.
/// The `.esaignore` is read from the document's project root, the same folder its configuration comes from.
///
/// invariant: an `.esaignore` with a line the matcher does not read is a failure, as it is on the
/// command line, and not a file that ignores nothing.
let isDocumentIgnored (document: obj) : Result<bool, AnalysisError> =
    match projectRoot (documentUri document) with
    | None -> Ok false
    | Some _ when includeFixtures (documentUri document) -> Ok false
    | Some(Path rootDir) ->
        loadIgnorePatterns rootDir
        |> Result.map (isIgnored (Path(documentFileName document)) (Path rootDir))
        |> Result.mapError ConfigurationFailed

/// The name the analysis knows a document by: its path from the root its project names files from.
///
/// decision: not the absolute path. Rules that read the path, such as the test-file check, then give
/// the same answer wherever the project is checked out, and the same as a scan from the project root.
/// A document outside every workspace folder has no such path and keeps its absolute one.
let private analysisName (document: obj) : string =
    match projectRoot (documentUri document) with
    | None -> documentFileName document
    | Some root ->
        Energy.Core.FsPath.relativePath (Energy.Core.Config.namingRoot root) (Path(documentFileName document))

/// Analyze an editor document with the configuration of its own project.
let private analyze loaded document =
    readAnalysisSettingsFor (documentUri document)
    |> Result.bind (fun settings -> analyzeSourceWith settings loaded (analysisName document) (documentText document))

/// Analyze the active document, logging a typed boundary failure and returning it to the caller.
///
/// decision: the failure is returned, not flattened to an empty finding list, so the composition root
/// can clear stale decorations and also tell the user why nothing is shown.
let analyzeDocument loaded document =
    analyze loaded document
    |> Result.map (fun violations ->
        // decision: the editor drops the syntax-error finding. A document is syntactically broken on most
        // keystrokes and the language's own tooling already marks the error; the finding exists for
        // reports, where nobody is looking at the source. SARIF export keeps it.
        violations
        |> List.filter (fun violation -> violation.Type <> Energy.Core.Violation.SyntaxError))
    |> Result.mapError (fun analysisError ->
        logError "Error analyzing document:" analysisError
        analysisError)
