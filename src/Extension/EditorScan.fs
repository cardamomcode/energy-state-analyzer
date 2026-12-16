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
open Energy.Extension.WorkspaceScan

/// The settings the editor has for a file.
let private settingsFor (Path file) =
    uriFromFilePath file |> Energy.Extension.Configuration.readAnalysisSettingsFor

/// Scan the wanted files of a workspace folder as the editor would analyze them when open.
let scanAsOpened cache grammar (root: string) (wanted: string -> bool) : Task<Result<Scan, string>> =
    task {
        let! scanned = scanWorkspace cache (Path root) grammar settingsFor wanted
        return scanned |> Result.mapError analysisErrorMessage
    }

/// Scan these files of a workspace folder as the editor would analyze them when open.
let scanListed cache grammar (root: string) (files: Path list) : Task<Result<Scan, string>> =
    task {
        let! scanned = scanFiles cache (Path root) grammar settingsFor files
        return scanned |> Result.mapError analysisErrorMessage
    }
