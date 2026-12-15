// # HotspotsModel
//
// What the hotspots view and the Explorer badges show: the state of each workspace folder, the view's
// settings, and the rows, badges, and tooltips decided from a ranking (HotspotsRequests.fs reads that from
// the hotspots module). It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.HotspotsModel

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.HotspotsRequests

/// What the view knows of one workspace folder.
type HotspotsState =
    | NotLoaded
    | Loading
    /// The hotspots cannot be read, and why, in words for the reader.
    | Unavailable of string
    | Ranked of HotspotReport

/// The settings of the view, as the editor holds them.
type HotspotSettings =
    {
        Since: string
        MinCommits: int
        MaxFilesPerCommit: int
        ExplorerBadges: bool
        RefreshOnSave: bool
    }

/// What a setting is when the editor holds none; the command line's defaults.
let defaultSettings: HotspotSettings =
    {
        Since = "6.months"
        MinCommits = 2
        MaxFilesPerCommit = 50
        ExplorerBadges = true
        RefreshOnSave = true
    }

/// How hot a hotspot is next to the heaviest.
type Heat =
    | Hot
    | Warm

/// A hotspot at least half as heavy as the heaviest is hot.
///
/// decision: heat is relative to the heaviest hotspot of the workspace folder and not a fixed number, since
/// scores and history lengths differ so much between codebases that no fixed weight means the same twice.
let private heatOf (heaviest: int) (hotspot: Hotspot) : Heat =
    if hotspot.Weight * 2 >= heaviest then Hot else Warm

/// What the Explorer shows beside a hotspot file.
type Decoration =
    {
        Badge: string
        Tooltip: string
        Heat: Heat
    }

/// The badge on a hotspot; hot and warm differ in color, not in shape.
let private badge = "🔥"

/// A word in the singular or plural, as the count asks.
let private plural (count: int) (word: string) = if count = 1 then word else word + "s"

/// The tooltip of a hotspot: why it is one, in the numbers it is ranked by.
let private tooltipOf (report: HotspotReport) (hotspot: Hotspot) : string =
    sprintf
        "Hotspot: %d %s since %s × score %d = %d\n%d lines changed. Top finding: %s (%s)."
        hotspot.Commits
        (plural hotspot.Commits "commit")
        report.Since
        hotspot.Score
        hotspot.Weight
        hotspot.LinesChanged
        hotspot.TopFinding.Type
        hotspot.TopFinding.Severity

/// The Explorer decoration of each hotspot file, by its path from the workspace folder.
let decorationsOf (report: HotspotReport) : Map<string, Decoration> =
    let heaviest = report.Hotspots |> List.map _.Weight |> List.fold max 0

    report.Hotspots
    |> List.map (fun hotspot ->
        hotspot.FilePath,
        {
            Badge = badge
            Tooltip = tooltipOf report hotspot
            Heat = heatOf heaviest hotspot
        })
    |> Map.ofList

/// A workspace folder, by the name the editor shows for it and its path.
type Folder = { Name: string; Root: string }

/// A workspace folder with what the view knows of it.
type FolderView =
    {
        Folder: Folder
        State: HotspotsState
        /// The Explorer decorations of its ranked files, by path from the folder.
        Decorations: Map<string, Decoration>
    }

/// What the view knows after a reading of a folder.
let stateOf (outcome: Result<HotspotReport, string>) : HotspotsState =
    match outcome with
    | Ok report -> Ranked report
    | Error reason -> Unavailable reason

/// A folder in a state, with the decorations that state calls for: those of the ranked files, and none
/// otherwise.
let folderView (folder: Folder) (state: HotspotsState) : FolderView =
    {
        Folder = folder
        State = state
        Decorations =
            match state with
            | Ranked report -> decorationsOf report
            | NotLoaded
            | Loading
            | Unavailable _ -> Map.empty
    }

/// What the view shows: nothing until the first reading is asked for, then each workspace folder.
type Phase =
    | NotStarted
    | Showing of FolderView list

/// A file's path from a workspace folder, written with `/`, or `None` when the file is not beneath it.
///
/// decision: the folder itself, a path that climbs out of it, and a path on another drive are all "not
/// beneath". A file whose name merely starts with two dots, such as `..hidden.py`, is beneath.
let pathFromFolder (root: Path) (file: Path) : string option =
    let relative = (relativePath root file).Replace(pathSeparator, "/")

    let climbs =
        relative = ".." || relative.StartsWith("../", System.StringComparison.Ordinal)

    let otherDrive = relative.Length > 1 && relative[1] = ':'
    let absolute = relative.StartsWith("/", System.StringComparison.Ordinal)

    if relative = "" || climbs || otherDrive || absolute then
        None
    else
        Some relative

/// The folder of a workspace that holds a file, with the file's path from it.
let folderHolding (folders: FolderView list) (file: Path) : (FolderView * string) option =
    folders
    |> List.tryPick (fun folder ->
        pathFromFolder (Path folder.Folder.Root) file
        |> Option.map (fun path -> folder, path))

/// What a row does when it is chosen, or shows when it is opened.
type Target =
    /// Nothing: a message.
    | Message
    /// A hotspot file, by the folder it is in and its path from it.
    | File of FileTarget
    /// A workspace folder, which holds the rows of its own, by its path.
    | Group of string

/// A file by the workspace folder that holds it and its path from there.
and FileTarget =
    {
        InFolder: string
        RelativePath: string
    }

/// One row of the view.
type Row =
    {
        Label: string
        Description: string
        Tooltip: string
        Target: Target
    }

let private message (text: string) : Row =
    {
        Label = text
        Description = ""
        Tooltip = text
        Target = Message
    }

/// The file name and the directory of a path written with `/`.
let private splitPath (path: string) : string * string =
    match path.LastIndexOf '/' with
    | -1 -> path, ""
    | at -> path.Substring(at + 1), path.Substring(0, at)

/// The row of one hotspot.
let private rowOf (root: string) (report: HotspotReport) (hotspot: Hotspot) : Row =
    let name, directory = splitPath hotspot.FilePath
    let numbers = sprintf "%d × %d = %d" hotspot.Commits hotspot.Score hotspot.Weight

    {
        Label = name
        Description =
            if directory = "" then
                numbers
            else
                directory + " · " + numbers
        Tooltip = tooltipOf report hotspot
        Target =
            File
                {
                    InFolder = root
                    RelativePath = hotspot.FilePath
                }
    }

/// How many skipped files a tooltip names.
let private namedSkipped = 10

/// The row that says which files the ranking leaves out, when there are any.
let private skippedRows (report: HotspotReport) : Row list =
    match report.Skipped with
    | [] -> []
    | skipped ->
        let count = List.length skipped

        let named =
            skipped
            |> List.truncate namedSkipped
            |> List.map (fun left -> left.FileName + ": " + left.Reason)

        let more =
            if count > namedSkipped then
                [ sprintf "… and %d more" (count - namedSkipped) ]
            else
                []

        [
            {
                Label = sprintf "%d %s could not be analyzed" count (plural count "file")
                Description = "left out of the ranking"
                Tooltip = String.concat "\n" (named @ more)
                Target = Message
            }
        ]

/// The rows for a folder in a state: its hotspots, or a message, then the files that were left out.
let rowsOf (root: string) (state: HotspotsState) : Row list =
    match state with
    | NotLoaded
    | Loading -> [ message "Reading the history…" ]
    | Unavailable reason -> [ message reason ]
    | Ranked report when List.isEmpty report.Hotspots ->
        message (
            sprintf
                "No hotspots: no file with findings changed in at least %d commits since %s."
                report.MinCommits
                report.Since
        )
        :: skippedRows report
    | Ranked report -> (report.Hotspots |> List.map (rowOf root report)) @ skippedRows report

/// What a folder's row says of it.
let private summaryOf (state: HotspotsState) : string =
    match state with
    | NotLoaded
    | Loading -> "reading…"
    | Unavailable _ -> "unavailable"
    | Ranked report ->
        let count = List.length report.Hotspots
        sprintf "%d %s" count (plural count "hotspot")

/// The rows at the top of the view. One workspace folder shows its rows directly; several each get a row
/// that holds theirs.
let topRows (phase: Phase) : Row list =
    match phase with
    | NotStarted -> [ message "Reading the history…" ]
    | Showing [] -> [ message "Open a folder to see its hotspots." ]
    | Showing [ only ] -> rowsOf only.Folder.Root only.State
    | Showing folders ->
        folders
        |> List.map (fun view ->
            {
                Label = view.Folder.Name
                Description = summaryOf view.State
                Tooltip = view.Folder.Root
                Target = Group view.Folder.Root
            })

/// The rows inside the row of a workspace folder.
let rowsInGroup (phase: Phase) (root: string) : Row list =
    match phase with
    | NotStarted -> []
    | Showing folders ->
        folders
        |> List.filter (fun view -> view.Folder.Root = root)
        |> List.collect (fun view -> rowsOf root view.State)
