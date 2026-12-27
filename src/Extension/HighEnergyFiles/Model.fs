// # Model
//
// What the high energy files view shows: the files of a workspace folder with findings, highest score first. It
// knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Model

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.RuleFocus.Model
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Scope
open Energy.Extension.Tree.Rows
open Energy.Extension.WorkspaceAnalysis

/// How many files a folder lists, as the command line's report does.
let listedFiles = 50

/// What a scan of a folder gave.
type Ranking =
    {
        Files: FileResult list
        Skipped: SkippedFile list
        Cover: Cover
    }

/// What the view knows of one workspace folder.
type FolderState =
    | Loading
    /// The folder cannot be read, and why, in words for the reader.
    | Unavailable of string
    | Scanned of Ranking

/// A workspace folder with what the view knows of it.
type FolderFiles = { Folder: Folder; State: FolderState }

/// The files with findings a focus shows, highest additive score first, and by path among equals.
///
/// decision: a file is scored by the findings in focus alone, so a focus on one rule ranks the files by that
/// rule and leaves out those it does not flag. A file with a syntax error stays under every focus
/// (RuleFocus/Model.fs), as the rules in focus could not read it in full.
/// decision: the additive score of the reports (Core/Report.fs) ranks the files, the same number the hotspots
/// view multiplies by commits, so that one side bar shows one kind of score.
let private ranked (focus: Focus) (files: FileResult list) : (FileSummary * FileResult) list =
    files
    |> List.map (fun file ->
        { file with
            Violations = focused focus file.Violations
        })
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

/// What stands in place of the files when none has a finding.
///
/// decision: a ranking says that no supported file has findings only when it analyzed every one.
/// decision: under a narrowed focus the message names the rules, so it is not read as a clean folder.
let private noneFlagged (focus: Focus) (ranking: Ranking) : Row list =
    let findings =
        match describe focus with
        | "" -> "findings"
        | rules -> "findings of " + rules

    let complete = speaksForAll ranking.Cover && List.isEmpty ranking.Skipped

    if nothingInScope ranking.Cover then
        [ message "Open a file to rank the files of its package." ]
    elif complete then
        [ message $"No %s{findings} in any supported file." ]
    elif List.isEmpty ranking.Files then
        [ message "No files were analyzed." ]
    else
        [ message $"No %s{findings} in the files that were analyzed." ]

/// The rows for a folder in a state: its highest-scoring files, or a message, then what was left out.
let private rowsOf (focus: Focus) (root: string) (state: FolderState) : Row list =
    match state with
    | Loading -> [ message "Scanning the files…" ]
    | Unavailable reason -> [ message reason ]
    | Scanned ranking ->
        let flagged = ranked focus ranking.Files
        let unlisted = List.length flagged - listedFiles

        let rows =
            match flagged with
            | [] -> noneFlagged focus ranking
            | _ -> flagged |> List.truncate listedFiles |> List.map (rowOf root)

        let more =
            if unlisted > 0 then
                let others = plural unlisted "file"
                [ message $"… and %d{unlisted} more %s{others} with findings" ]
            else
                []

        rows @ more @ coverageRows ranking.Cover @ skippedRows ranking.Skipped

/// What a folder's row says of it.
let private summaryOf (focus: Focus) (state: FolderState) : string =
    match state with
    | Loading -> "scanning…"
    | Unavailable _ -> "unavailable"
    | Scanned ranking when nothingInScope ranking.Cover -> "nothing in scope"
    | Scanned ranking ->
        let count = List.length (ranked focus ranking.Files)
        let flagged = plural count "file"
        $"%d{count} %s{flagged} with findings"

/// What the header of the view says beside its title: the rules in focus, then the scopes it covers.
let headerOf (focus: Focus) (scope: string) : string =
    [ describe focus; scope ]
    |> List.filter (fun part -> part <> "")
    |> String.concat " · "

/// The folders as the parts of a tree, showing the findings in focus.
let sectionsOf (focus: Focus) (folders: FolderFiles list) : Section list =
    folders
    |> List.map (fun folder ->
        {
            Folder = folder.Folder
            Summary = summaryOf focus folder.State
            Rows = rowsOf focus folder.Folder.Root folder.State
        })
