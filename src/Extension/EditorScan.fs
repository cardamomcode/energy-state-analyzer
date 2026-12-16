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

/// Scan the wanted files of a workspace folder as the editor would analyze them when open.
let scanAsOpened cache grammar (root: string) (wanted: string -> bool) : Task<Result<Scan, string>> =
    task {
        let settingsFor (Path file) =
            uriFromFilePath file |> Energy.Extension.Configuration.readAnalysisSettingsFor

        let! scanned = scanWorkspace cache (Path root) grammar settingsFor wanted
        return scanned |> Result.mapError analysisErrorMessage
    }
