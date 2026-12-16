// # EditorScan
//
// Scans a workspace folder with the settings the editor has for each file, for the views of the side bar.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.EditorScan

open System.Threading.Tasks

open Energy.Core.AnalysisError
open Energy.Core.Paths
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Selection
open Energy.Extension.WorkspaceScan

/// The settings the editor has for a file.
let private settingsFor (Path file) =
    uriFromFilePath file |> Energy.Extension.Configuration.readAnalysisSettingsFor

/// Scan the files of a workspace folder that are in scope, as the editor would analyze them when open.
/// `wanted` says, by path from the folder, which files the caller ranks.
let scanScoped cache grammar (root: string) (wanted: string -> bool) : Task<Result<Scan * Cover, string>> =
    task {
        match! selectFiles root wanted with
        | Error reason -> return Error reason
        | Ok selection ->
            let! scanned = scanFiles cache (Path root) grammar settingsFor selection.Files

            return
                match scanned with
                | Ok scan -> Ok(scan, selection.Cover)
                | Error reason -> Error(analysisErrorMessage reason)
    }
