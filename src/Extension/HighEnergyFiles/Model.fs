// # Model
//
// What the high energy files view shows: the files of a workspace folder with findings, highest score first. It
// knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Model

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.HighEnergyFiles.Scope
open Energy.Extension.Tree.Rows
open Energy.Extension.WorkspaceAnalysis

/// How many files a folder lists, as the command line's report does.
let listedFiles = 50

/// What a scan of a folder gave.
type Ranking =
    {
        Files: FileResult list
        Skipped: SkippedFile list
        /// The generated and very large files that were not analyzed, each with why.
        LeftOut: string list
        /// The folders in scope that could not be read.
        Unreadable: string list
        Coverage: Coverage
    }

/// What the view knows of one workspace folder.
type FolderState =
    | Loading
    /// The folder cannot be read, and why, in words for the reader.
    | Unavailable of string
    | Scanned of Ranking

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

/// How many left-out files or unread folders a tooltip names.
let private namedInTooltip = 10

/// The notes of what a scope did not reach.
let private notesOf (coverage: Coverage) : string list =
    match coverage with
    | Whole -> []
    | Scoped(_, notes) -> notes

/// A row that counts what was left out and names it in its tooltip, or none when nothing was.
let private countRow (label: int -> string) (names: string list) : Row list =
    match names with
    | [] -> []
    | _ ->
        [
            {
                Label = label (List.length names)
                Description = ""
                Tooltip = names |> List.truncate namedInTooltip |> String.concat "\n"
                Target = Message
            }
        ]

/// The rows that say what a ranking does not cover.
let private coverageRows (ranking: Ranking) : Row list =
    let leftOut count =
        let files = plural count "file"
        $"%d{count} generated or very large %s{files} left out"

    let unread count =
        let folders = plural count "folder"
        $"%d{count} %s{folders} could not be read"

    (notesOf ranking.Coverage |> List.map message)
    @ countRow leftOut ranking.LeftOut
    @ countRow unread ranking.Unreadable

/// What stands in place of the files when none has a finding.
///
/// decision: a ranking says that no supported file has findings only when it analyzed every one.
let private noneFlagged (ranking: Ranking) : Row list =
    let complete =
        List.isEmpty ranking.Skipped
        && List.isEmpty ranking.LeftOut
        && List.isEmpty ranking.Unreadable

    match ranking.Coverage with
    | Scoped([], _) -> [ message "Open a file to rank the files of its package." ]
    | Whole when complete -> [ message "No findings in any supported file." ]
    | _ when List.isEmpty ranking.Files && not complete -> []
    | _ -> [ message "No findings in the files that were analyzed." ]

/// The rows for a folder in a state: its highest-scoring files, or a message, then what was left out.
let private rowsOf (root: string) (state: FolderState) : Row list =
    match state with
    | Loading -> [ message "Scanning the files…" ]
    | Unavailable reason -> [ message reason ]
    | Scanned ranking ->
        let flagged = ranked ranking.Files
        let unlisted = List.length flagged - listedFiles

        let rows =
            match flagged with
            | [] -> noneFlagged ranking
            | _ -> flagged |> List.truncate listedFiles |> List.map (rowOf root)

        let more =
            if unlisted > 0 then
                let others = plural unlisted "file"
                [ message $"… and %d{unlisted} more %s{others} with findings" ]
            else
                []

        rows @ more @ coverageRows ranking @ skippedRows ranking.Skipped

/// What a folder's row says of it.
let private summaryOf (state: FolderState) : string =
    match state with
    | Loading -> "scanning…"
    | Unavailable _ -> "unavailable"
    | Scanned { Coverage = Scoped([], _) } -> "nothing in scope"
    | Scanned ranking ->
        let count = List.length (ranked ranking.Files)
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

/// What the header of the view says it covers: the scopes of the open files, or nothing when every folder
/// was taken whole.
let scopeOf (states: FolderState list) : string =
    states
    |> List.collect (fun state ->
        match state with
        | Scanned { Coverage = Scoped(scopes, _) } -> scopes
        | _ -> [])
    |> String.concat ", "
