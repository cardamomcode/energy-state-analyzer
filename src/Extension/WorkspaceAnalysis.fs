// # WorkspaceAnalysis
//
// The parts of scanning a workspace that need no editor: listing its supported files with their projects, and
// analyzing one file through the module of its language, with the settings of its project. The SARIF export
// (SarifExport.fs) and the hotspots view (WorkspaceScan.fs) both scan this way, so both read a file as the
// open editor does. Nothing here imports the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.WorkspaceAnalysis

open System.Threading.Tasks

open Fable.Core

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.ConfigurationValues
open Energy.Extension.Grammar
open Energy.Extension.ModuleAnalysis

/// Read a workspace file as UTF-8, mapping filesystem failure to SourceReadFailed with the file identity.
let private readSource (Path fileName as filePath) =
    Energy.Core.NodeInterop.readFileSyncSafe filePath (Encoding "utf8")
    |> Result.mapError (fun message -> SourceReadFailed(fileName, message))

/// A file left out of a scan, and why.
type SkippedFile = { FileName: string; Reason: string }

/// One export file with the settings of its project.
type ExportFile =
    {
        File: Energy.Core.Scan.ProjectFile
        Settings: AnalysisSettings
    }

/// Resolve, read, and analyze one workspace file for the export report.
///
/// decision: the analysis knows the file by its path from its project root, as the open editor does, and
/// the report names it by its path from the workspace folder, where the report is written.
let analyzeFile workspaceDir grammar (export: ExportFile) =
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
let yieldToHost () : Task<unit> = nativeOnly

/// Resolve workspace files and their projects without letting a directory read reject the command task.
let resolveFiles (Path root as workspaceDir) =
    try
        Energy.Core.Scan.resolveSupportedFiles [ root ] root
        |> Result.bind (Energy.Core.Scan.withProjects workspaceDir)
        |> Result.mapError ConfigurationFailed
    with error ->
        Error(SourceReadFailed(root, string<exn> error))
