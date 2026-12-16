// # Model
//
// What the hotspots view and the Explorer badges show: the state of each workspace folder, the view's
// settings, and the rows, badges, and tooltips decided from a ranking (Hotspots/Requests.fs reads that from
// the hotspots module). It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.Model

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Hotspots.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Tree.Rows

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
    }

/// What a setting is when the editor holds none; the command line's defaults.
let defaultSettings: HotspotSettings =
    {
        Since = "6.months"
        MinCommits = 2
        MaxFilesPerCommit = 50
        ExplorerBadges = true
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

/// The tooltip of a hotspot: why it is one, in the numbers it is ranked by.
let private tooltipOf (report: HotspotReport) (hotspot: Hotspot) : string =
    let commits = plural hotspot.Commits "commit"

    $"Hotspot: %d{hotspot.Commits} %s{commits} since %s{report.Since} × score %d{hotspot.Score} = %d{hotspot.Weight}\n%d{hotspot.LinesChanged} lines changed. Top finding: %s{hotspot.TopFinding.Type} (%s{hotspot.TopFinding.Severity})."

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

/// The row of one hotspot.
let private rowOf (root: string) (report: HotspotReport) (hotspot: Hotspot) : Row =
    fileRow
        {
            InFolder = root
            RelativePath = hotspot.FilePath
        }
        {
            RankedBy = $"%d{hotspot.Commits} × %d{hotspot.Score} = %d{hotspot.Weight}"
            Tooltip = tooltipOf report hotspot
        }

/// What stands in place of the hotspots when there are none.
///
/// decision: a ranking that did not analyze every file says so, and does not speak for the folder.
let private noHotspots (report: HotspotReport) : Row =
    let changed =
        $"changed in at least %d{report.MinCommits} commits since %s{report.Since}."

    if nothingInScope report.Cover then
        message "Open a file to rank the hotspots of its package."
    elif speaksForAll report.Cover && List.isEmpty report.Skipped then
        message $"No hotspots: no file with findings %s{changed}"
    else
        message $"No hotspots: no file that was analyzed and has findings %s{changed}"

/// The rows for a folder in a state: its hotspots, or a message, then what was left out.
let rowsOf (root: string) (state: HotspotsState) : Row list =
    match state with
    | NotLoaded
    | Loading -> [ message "Reading the history…" ]
    | Unavailable reason -> [ message reason ]
    | Ranked report ->
        let rows =
            match report.Hotspots with
            | [] -> [ noHotspots report ]
            | hotspots -> hotspots |> List.map (rowOf root report)

        rows @ coverageRows report.Cover @ skippedRows report.Skipped

/// What a folder's row says of it.
let private summaryOf (state: HotspotsState) : string =
    match state with
    | NotLoaded
    | Loading -> "reading…"
    | Unavailable _ -> "unavailable"
    | Ranked report when nothingInScope report.Cover -> "nothing in scope"
    | Ranked report ->
        let count = List.length report.Hotspots
        let hotspots = plural count "hotspot"
        $"%d{count} %s{hotspots}"

/// The folders as the parts of a tree.
let private sectionsOf (folders: FolderView list) : Section list =
    folders
    |> List.map (fun view ->
        {
            Folder = view.Folder
            Summary = summaryOf view.State
            Rows = rowsOf view.Folder.Root view.State
        })

/// The rows at the top of the view.
let topRows (phase: Phase) : Row list =
    match phase with
    | NotStarted -> [ message "Reading the history…" ]
    | Showing folders -> topOf "Open a folder to see its hotspots." (sectionsOf folders)

/// The rows inside the row of a workspace folder.
let rowsInGroup (phase: Phase) (root: string) : Row list =
    match phase with
    | NotStarted -> []
    | Showing folders -> insideOf root (sectionsOf folders)
