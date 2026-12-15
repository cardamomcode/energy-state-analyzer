// # SarifExport
//
// The explicit export command scans the first workspace folder with the activation's grammar cache. Each
// file is analyzed with the configuration of its own project, as it is when open in the editor. The
// command reads files from disk, analyzes sequentially, and writes .energy-state/latest.sarif only after
// all analyses succeed. Errors are surfaced to the user; a write failure is typed but is not an atomic
// rollback. Successful writes are opened in the editor.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.SarifExport

open System.Threading.Tasks

open Fable.Core
open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.ConfigurationValues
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

/// One export file with the settings of its project.
type private ExportFile =
    {
        File: Energy.Core.Scan.ProjectFile
        Settings: AnalysisSettings
    }

/// Resolve, read, and analyze one workspace file for the export report.
///
/// decision: the analysis knows the file by its path from its project root, as the open editor does, and
/// the report names it by its path from the workspace folder, where the report is written.
let private analyzeFile workspaceDir grammar (export: ExportFile) =
    let (Path fileName as file) = export.File.File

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
                        | Some language ->
                            let root = Energy.Core.Config.namingRoot export.File.Project
                            analyzeSourceWith export.Settings language (relativePath root file) source)
                    |> Result.map (fun violations ->
                        let fileResult: Energy.Core.Report.FileResult =
                            {
                                // invariant: a SARIF location is a URI, so it is spelled with `/` on
                                // every platform.
                                FilePath = (relativePath workspaceDir file).Replace(pathSeparator, "/")
                                Violations = violations
                            }

                        fileResult)
    }

/// Let the editor's other work run before going on.
///
/// decision: a timer phase is waited for and not a resolved task, which resumes before any event is
/// handled. Without it a large workspace holds the extension host until the whole scan has ended.
[<Emit("new Promise((resolve) => setImmediate(resolve))")>]
let private yieldToHost () : Task<unit> = nativeOnly

/// Analyze export files sequentially in input order. Stop on the first error and return no partial report;
/// an empty list succeeds with no rows.
let rec private analyzeFiles workspaceDir grammar files =
    task {
        match files with
        | [] -> return Ok []
        | file :: remaining ->
            do! yieldToHost ()
            let! current = analyzeFile workspaceDir grammar file

            match current with
            | Error error -> return Error error
            | Ok result ->
                let! rest = analyzeFiles workspaceDir grammar remaining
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

/// Resolve workspace files and their projects without letting a directory read reject the command task.
let private resolveFiles (Path root as workspaceDir) =
    try
        Energy.Core.Scan.resolveSupportedFiles [ root ] root
        |> Result.bind (Energy.Core.Scan.withProjects workspaceDir)
        |> Result.mapError ConfigurationFailed
    with error ->
        Error(SourceReadFailed(root, string<exn> error))

/// Give every file the settings of its project, reading each project's settings once, from its first
/// file. The first project whose settings cannot be read fails the export. File order is kept.
let private withSettings settingsFor (files: Energy.Core.Scan.ProjectFile list) =
    files
    |> List.groupBy (fun file -> file.Project)
    |> List.fold
        (fun exported (_, projectFiles) ->
            exported
            |> Result.bind (fun earlier ->
                settingsFor (List.head projectFiles).File
                |> Result.map (fun settings ->
                    earlier
                    @ (projectFiles |> List.map (fun file -> { File = file; Settings = settings })))))
        (Ok [])
    |> Result.map (List.sortBy (fun export -> export.File.File))

/// Scan a workspace and analyze every supported file with the settings of its project, in path order. The
/// report names each file by its path from the workspace folder, written with `/`. `settingsFor` reads the
/// analysis settings that govern one file. The first failure fails the scan; no partial result is returned.
let analyzeWorkspace
    (workspaceDir: Path)
    grammar
    settingsFor
    : Task<Result<Energy.Core.Report.FileResult list, AnalysisError>> =
    task {
        match resolveFiles workspaceDir |> Result.bind (withSettings settingsFor) with
        | Error error -> return Error error
        | Ok files -> return! analyzeFiles workspaceDir grammar files
    }

/// Scan a workspace and write the report beneath its root, so relative SARIF locations resolve there.
/// `settingsFor` reads the analysis settings that govern one file.
let export (workspaceDir: Path) grammar settingsFor : Task<Result<Path, AnalysisError>> =
    task {
        let! analysis = analyzeWorkspace workspaceDir grammar settingsFor
        return analysis |> Result.bind (writeReport workspaceDir)
    }

/// The first workspace folder's filesystem path, or None when no folder is open.
let workspaceRoot () =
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
            let settingsFor (Path file) =
                Energy.Extension.Vscode.Presentation.uriFromFilePath file
                |> Energy.Extension.Configuration.readAnalysisSettingsFor

            let! result = export (Path root) grammar settingsFor

            match result with
            | Error analysisError ->
                showErrorMessage window ("Could not export SARIF: " + analysisErrorMessage analysisError)
            | Ok reportPath ->
                let (Path reportFile) = reportPath

                let! _ =
                    showTextDocument window (Energy.Extension.Vscode.Presentation.uriFromFilePath reportFile)

                showInformationMessage window ("SARIF report exported to " + root + "/.energy-state/latest.sarif")
    }
