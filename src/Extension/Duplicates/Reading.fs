// # Reading
//
// Reads the duplicates of a workspace folder: compares the files in scope (Scoping/Selection.fs) with each
// other (Compare.fs), under the settings the editor holds.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Reading

open System.Threading.Tasks

open Energy.Core.Paths
open Energy.Extension.Duplicates.Compare
open Energy.Extension.Duplicates.Model
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Scoping.Selection
open Energy.Extension.Tree.FolderReading
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Workspace

/// The settings section of the view.
let private settingsSection = "energyStateAnalyzer.duplicates"

/// The settings section of the extension, which says whether test files are included.
let private analysisSection = "energyStateAnalyzer"

/// The view's settings as the editor holds them now.
let private readSettings () : DuplicateSettings =
    let configuration = getConfiguration workspace settingsSection
    let analysis = getConfiguration workspace analysisSection

    {
        MinTokens = getConfigurationValue configuration "minTokens" defaultSettings.MinTokens
        MinCopies = getConfigurationValue configuration "minCopies" defaultSettings.MinCopies
        IncludeTestFiles = getConfigurationValue analysis "includeTestFiles" defaultSettings.IncludeTestFiles
    }

/// Read a workspace folder, as the files open in the editor scope it.
///
/// decision: the files compared are those the other views of the side bar analyze, so a large workspace
/// folder is compared one package at a time and a copy in another package is not found. The command line
/// compares whatever paths it is given.
let private readFolder grammar (root: string) : Task<FolderState> =
    task {
        match! selectFiles root (fun _ -> true) with
        | Error reason -> return Unavailable reason
        | Ok selection ->
            let! compared = compareFiles grammar (Path root) (readSettings ()) selection.Files

            return
                match compared with
                | Error reason -> Unavailable reason
                | Ok comparison ->
                    Found
                        {
                            Comparison = comparison
                            Cover = selection.Cover
                        }
    }

/// Read workspace folders in turn, and show each as soon as it is read (Tree/FolderReading.fs).
let readAll getGrammar update folders : Task<unit> =
    readFolders
        {
            Loading = Loading
            Unavailable = Unavailable
            Read = readFolder
        }
        getGrammar
        update
        folders
