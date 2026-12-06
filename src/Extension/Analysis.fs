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
open Energy.Extension.Vscode.Workspace

/// Log a contextual message and the formatted typed analysis failure to the extension console.
let private logError (message: string) (analysisError: AnalysisError) : unit =
    console.error (message, analysisErrorMessage analysisError)

/// A standalone document has no workspace root from which an .esaignore can be read, so it is
/// intentionally never ignored. includeFixtures is an editor-only override; scans always honor it.
let isDocumentIgnored (document: obj) =
    match workspaceFolderFor workspace (documentUri document) with
    | null -> false
    | folder when includeFixtures (documentUri document) -> false
    | folder ->
        let rootDir = workspaceFolderUri folder |> uriFsPath

        loadIgnorePatterns rootDir
        |> isIgnored (Path(documentFileName document)) (Path rootDir)

/// The name the analysis knows a document by: its path from its workspace folder.
///
/// decision: not the absolute path. Rules that read the path, such as the test-file check, then give
/// the same answer wherever the project is checked out, and the same as a scan from the project root.
/// A document outside every workspace folder has no such path and keeps its absolute one.
let private analysisName (document: obj) : string =
    match workspaceFolderFor workspace (documentUri document) with
    | null -> documentFileName document
    | folder ->
        Energy.Core.FsPath.relativePath (Path(workspaceFolderUri folder |> uriFsPath)) (Path(documentFileName document))

/// Analyze an editor document with the configuration of its own workspace folder.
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
