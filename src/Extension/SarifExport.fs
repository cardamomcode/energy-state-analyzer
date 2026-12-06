// # SarifExport
//
// The explicit export command scans the first workspace folder with its resolved policy and the
// activation's grammar cache. It reads files from disk, analyzes sequentially, and writes .energy-
// state/latest.sarif only after all analyses succeed. Errors are surfaced to the user; a write failure is
// typed but is not an atomic rollback. Successful writes are opened in the editor.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.SarifExport

open System.Threading.Tasks

open Fable.Core
open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.ModuleAnalysis
open Energy.Extension.Grammar
open Energy.Extension.Vscode.Host

/// Serialize the SARIF object as two-space-indented JSON before writing the report.
[<Emit("JSON.stringify($0, null, 2)")>]
let private stringify (value: obj) : string = nativeOnly

/// Read a workspace file as UTF-8, mapping filesystem failure to SourceReadFailed with the file identity.
let private readSource (Path fileName as filePath) =
    Energy.Core.NodeInterop.readFileSyncSafe filePath (Encoding "utf8")
    |> Result.mapError (fun message -> SourceReadFailed(fileName, message))

/// Resolve, read, and analyze one workspace file for the export report.
let private analyzeFile rootDir grammar settings (Path fileName as file) =
    task {
        match Energy.Core.SupportedFiles.languageIdForFile fileName with
        | None -> return Error(UnsupportedLanguage fileName)
        | Some languageId ->
            match readSource file with
            | Error error -> return Error error
            | Ok source ->
                let! loaded = getOrLoadLanguage languageId grammar

                return
                    loaded
                    |> Result.bind (function
                        | None -> Error(UnsupportedLanguage fileName)
                        | Some language -> analyzeSourceWith settings language (relativePath rootDir file) source)
                    |> Result.map (fun violations ->
                        let fileResult: Energy.Core.Report.FileResult =
                            {
                                FilePath = relativePath rootDir file
                                Violations = violations
                            }

                        fileResult)
    }

/// Analyze export files sequentially in input order. Stop on the first error and return no partial report;
/// an empty list succeeds with no rows.
let rec private analyzeFiles rootDir grammar settings files =
    task {
        match files with
        | [] -> return Ok []
        | file :: remaining ->
            let! current = analyzeFile rootDir grammar settings file

            match current with
            | Error error -> return Error error
            | Ok result ->
                let! rest = analyzeFiles rootDir grammar settings remaining
                return rest |> Result.map (fun results -> result :: results)
    }

/// Create .energy-state if needed and overwrite latest.sarif with the rendered report. Return its path only
/// after the synchronous write succeeds; failures become ReportWriteFailed and may leave a directory or
/// partial file.
let private writeReport rootDir results =
    let reportDirectory = joinPath rootDir (Path ".energy-state")
    let reportPath = joinPath reportDirectory (Path "latest.sarif")

    try
        ensureDirectory reportDirectory
        writeTextFile reportPath (stringify (Energy.Core.ReportSarif.renderSarif results))
        Ok reportPath
    with error ->
        let (Path fileName) = reportPath
        Error(ReportWriteFailed(fileName, string<exn> error))

/// Resolve workspace files without letting a directory read reject the command task.
let private resolveFiles (Path root) =
    try
        Energy.Core.Scan.resolveSupportedFiles [ root ] root |> Ok
    with error ->
        Error(SourceReadFailed(root, string<exn> error))

/// Scan a workspace and write the report beneath its root, so relative SARIF locations resolve there.
let export (rootDir: Path) grammar settings : Task<Result<Path, AnalysisError>> =
    task {
        match resolveFiles rootDir with
        | Error error -> return Error error
        | Ok files ->
            let! analysis = analyzeFiles rootDir grammar settings files
            return analysis |> Result.bind (writeReport rootDir)
    }

/// Select the first workspace folder for explicit SARIF export, or None if no folder is open.
let private workspaceRoot () =
    Energy.Extension.Vscode.Workspace.workspaceFolders workspace
    |> Option.ofObj
    |> Option.map (fun folders -> unbox<obj array> folders)
    |> Option.bind Array.tryHead
    |> Option.map (
        Energy.Extension.Vscode.Workspace.workspaceFolderUri
        >> Energy.Extension.Vscode.Document.uriFsPath
    )

/// Create the explicit workspace-export command without coupling it to extension lifecycle state.
let createCommand getGrammar () : Task<unit> =
    task {
        match workspaceRoot (), getGrammar () with
        | None, _ -> showErrorMessage window "Open a workspace folder before exporting a SARIF report."
        | _, None -> showErrorMessage window "Energy State Analyzer is not ready to export a SARIF report."
        | Some root, Some grammar ->
            let resource = Energy.Extension.Vscode.Presentation.uriFromFilePath root

            let! result =
                match Energy.Extension.Configuration.readAnalysisSettingsFor resource with
                | Error error -> Task.FromResult(Error error)
                | Ok settings -> export (Path root) grammar settings

            match result with
            | Error analysisError ->
                showErrorMessage window ("Could not export SARIF: " + analysisErrorMessage analysisError)
            | Ok reportPath ->
                let (Path reportFile) = reportPath

                let! _ =
                    showTextDocument window (Energy.Extension.Vscode.Presentation.uriFromFilePath reportFile)

                showInformationMessage window ("SARIF report exported to " + root + "/.energy-state/latest.sarif")
    }
