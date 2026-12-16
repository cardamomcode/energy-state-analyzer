// # Editor
//
// What the High Energy Files view asks of the editor before a reading: the files that are open in it, and the
// limits of a scope.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Editor

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.HighEnergyFiles.Scope
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace

/// The settings section of the view.
let private viewSection = "energyStateAnalyzer.highEnergyFiles"

/// The limits as the editor has them now.
let currentLimits () : Limits =
    let configuration = getConfiguration workspace viewSection

    { defaultLimits with
        FilesPerScope = getConfigurationValue configuration "maxFilesPerScope" defaultLimits.FilesPerScope
    }

/// The files open in the editor.
let openPaths () : Path list =
    openFilePaths window |> Array.map Path |> Array.toList

/// The directories of the open files, which decide the scope.
let openDirectories () : string list =
    openPaths ()
    |> List.map (dirname >> fun (Path directory) -> directory)
    |> List.distinct
    |> List.sort
