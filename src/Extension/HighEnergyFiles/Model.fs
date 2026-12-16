// # Model
//
// What the high energy files view shows: the files of a workspace folder with findings, highest score first. It
// knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Model

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.Tree.Rows
open Energy.Extension.WorkspaceAnalysis

/// How many files a folder lists, as the command line's report does.
let listedFiles = 50

/// What the view knows of one workspace folder.
type FolderState =
    | Loading
    /// The folder cannot be read, and why, in words for the reader.
    | Unavailable of string
    | Scanned of files: FileResult list * skipped: SkippedFile list

/// A workspace folder with what the view knows of it.
type FolderFiles = { Folder: Folder; State: FolderState }

/// The files with findings, highest additive score first, and by path among equals.
///
/// decision: the additive score of the reports (Core/Report.fs) ranks the files, the same number the hotspots
/// view multiplies by commits, so that one side bar shows one kind of score.
let private ranked (files: FileResult list) : (FileSummary * FileResult) list =
    files
    |> List.filter (fun file -> not (List.isEmpty file.Violations))
    |> List.map (fun file -> summarizeFile file, file)
    |> List.sortWith (fun (left, _) (right, _) ->
        match compare right.Score left.Score with
        | 0 -> compare left.FilePath right.FilePath
        | higher -> higher)

/// The first of a file's most serious findings.
let private topFinding (file: FileResult) : string =
    let rank severity =
        match severity with
        | Low -> 0
        | Medium -> 1
        | High -> 2

    let top =
        file.Violations
        |> List.reduce (fun found next ->
            if rank next.Severity > rank found.Severity then
                next
            else
                found)

    $"%s{violationTypeName top.Type} (%s{severityName top.Severity})"

/// The row of one file.
let private rowOf (root: string) (summary: FileSummary, file: FileResult) : Row =
    let counts = summary.Counts

    fileRow
        {
            InFolder = root
            RelativePath = summary.FilePath
        }
        {
            RankedBy = $"score %d{summary.Score}"
            Tooltip =
                $"Score %d{summary.Score}: %d{counts.High} high, %d{counts.Medium} medium, %d{counts.Low} low.\nTop finding: %s{topFinding file}."
        }

/// The rows for a folder in a state: its highest-scoring files, or a message, then the files that were left out.
let private rowsOf (root: string) (state: FolderState) : Row list =
    match state with
    | Loading -> [ message "Scanning the files…" ]
    | Unavailable reason -> [ message reason ]
    | Scanned(files, skipped) ->
        let flagged = ranked files
        let unlisted = List.length flagged - listedFiles

        let rows =
            match flagged with
            // A scan that left files out cannot say that there are no findings.
            | [] when not (List.isEmpty skipped) && List.isEmpty files -> []
            | [] when not (List.isEmpty skipped) -> [ message "No findings in the files that could be analyzed." ]
            | [] -> [ message "No findings in any supported file." ]
            | _ -> flagged |> List.truncate listedFiles |> List.map (rowOf root)

        let more =
            if unlisted > 0 then
                let others = plural unlisted "file"
                [ message $"… and %d{unlisted} more %s{others} with findings" ]
            else
                []

        rows @ more @ skippedRows skipped

/// What a folder's row says of it.
let private summaryOf (state: FolderState) : string =
    match state with
    | Loading -> "scanning…"
    | Unavailable _ -> "unavailable"
    | Scanned(files, _) ->
        let count = List.length (ranked files)
        let flagged = plural count "file"
        $"%d{count} %s{flagged} with findings"

/// The folders as the parts of a tree.
let sectionsOf (folders: FolderFiles list) : Section list =
    folders
    |> List.map (fun folder ->
        {
            Folder = folder.Folder
            Summary = summaryOf folder.State
            Rows = rowsOf folder.Folder.Root folder.State
        })
