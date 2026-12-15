// # HotspotsModel
//
// What the hotspots view and the Explorer badges show: the state of the view, its settings, and the rows,
// badges, and tooltips decided from a ranking (HotspotsRequests.fs reads that from the hotspots module). It
// knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.HotspotsModel

open Energy.Extension.HotspotsRequests

/// What the view knows.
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
/// decision: heat is relative to the heaviest hotspot of the workspace and not a fixed number, since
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

/// One row of the view: a hotspot, or a message when there is none to show.
type Row =
    {
        Label: string
        Description: string
        Tooltip: string
        /// The hotspot's path from the workspace folder; `None` for a message.
        FilePath: string option
    }

let private message (text: string) : Row =
    {
        Label = text
        Description = ""
        Tooltip = text
        FilePath = None
    }

/// The file name and the directory of a path written with `/`.
let private splitPath (path: string) : string * string =
    match path.LastIndexOf '/' with
    | -1 -> path, ""
    | at -> path.Substring(at + 1), path.Substring(0, at)

/// The row of one hotspot.
let private rowOf (report: HotspotReport) (hotspot: Hotspot) : Row =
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
        FilePath = Some hotspot.FilePath
    }

/// The rows of the view for what it knows.
let rowsOf (state: HotspotsState) : Row list =
    match state with
    | NotLoaded
    | Loading -> [ message "Reading the history…" ]
    | Unavailable reason -> [ message reason ]
    | Ranked report when List.isEmpty report.Hotspots ->
        [
            message (
                sprintf
                    "No hotspots: no file with findings changed in at least %d commits since %s."
                    report.MinCommits
                    report.Since
            )
        ]
    | Ranked report -> report.Hotspots |> List.map (rowOf report)

/// What the view knows after a reading.
let stateOf (outcome: Result<HotspotReport, string>) : HotspotsState =
    match outcome with
    | Ok report -> Ranked report
    | Error reason -> Unavailable reason

/// The Explorer decorations of what the view knows: those of the ranked files, and none otherwise.
let decorationsOfState (state: HotspotsState) : Map<string, Decoration> =
    match state with
    | Ranked report -> decorationsOf report
    | NotLoaded
    | Loading
    | Unavailable _ -> Map.empty
