// # Pace
//
// When the duplicates view compares again without being asked. Nothing is kept between its readings, and a
// module compares its files in one call that the editor waits for, so a change is not always worth a new
// reading. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Pace

open Energy.Extension.Duplicates.Model
open Energy.Extension.Scoping.Scope

/// How long the editor may wait for a reading, in milliseconds, for the view to repeat it without being
/// asked.
///
/// decision: a reading that holds the editor longer than this would hold it after every save. Most folders
/// are compared in well under a second; a folder of very large files can take several.
let private quickReading = 1000.0

/// Whether a reading held the editor too long to be repeated without being asked.
///
/// invariant: only the time the modules took to compare counts (`Comparison.Waited`), over all folders
/// together. Walking the folders, reading the files and loading a module the first time give the editor
/// its turn, and other work that runs meanwhile is not the reading's.
let isSlow (folders: FolderDuplicates list) : bool =
    let waited =
        folders
        |> List.sumBy (fun shown ->
            match shown.State with
            | Found found -> found.Comparison.Waited
            | Loading
            | Unavailable _ -> 0.0)

    waited > quickReading

/// Whether other open files can change what is compared: some folder was compared by the scopes of the
/// open files, or is not compared yet.
///
/// decision: a folder that was compared whole is compared whole whatever is open, and nothing is kept
/// between readings, so comparing it again for a file that was opened would hold the editor for the list
/// it already shows.
let scopeDecides (folders: FolderDuplicates list) : bool =
    folders
    |> List.exists (fun shown ->
        match shown.State with
        | Found found -> found.Cover.Coverage <> Whole
        | Loading
        | Unavailable _ -> true)

/// The settings that change the list: what counts as a duplicate, whether test files are compared, and
/// how much of a large folder is in scope. The checks and their thresholds change nothing in it.
let settingsOfTheList: string list =
    [
        "energyStateAnalyzer.duplicates"
        "energyStateAnalyzer.includeTestFiles"
        "energyStateAnalyzer.scope"
    ]
