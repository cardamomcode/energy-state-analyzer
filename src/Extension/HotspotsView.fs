// # HotspotsView
//
// The hotspots view and the Explorer badges: files that change often and score badly, ranked by commits
// times score. The first workspace folder is read when the view is first shown, when the reader asks, when
// its settings change, and when its repository moves to another commit; never on a keystroke, as findings
// of unsaved edits would be ranked against history they are not part of. Reading scans the folder on disk
// (SarifExport.analyzeWorkspace), runs `git` (HotspotsHistory.fs), and has the hotspots module rank the
// two. Failures show in the view as a row and never as a notification.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.HotspotsView

open System.Threading.Tasks

open Fable.Core.JsInterop

open Energy.Extension.Grammar
open Energy.Extension.HotspotsModel
open Energy.Extension.HotspotsProviders
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace

/// The identifier of the view, as the extension's manifest contributes it.
let private viewId = "energyStateAnalyzer.hotspots"

/// The settings section of the view.
let private settingsSection = "energyStateAnalyzer.hotspots"

/// The identifier of the view container, which a command of the host focuses.
let private containerCommand = "workbench.view.extension.energyStateAnalyzer"

/// The command that reads the history again.
let private refreshCommand = "energy-state-analyzer.refreshHotspots"

/// The command that shows the view.
let private showCommand = "energy-state-analyzer.showHotspots"

let private readSettings () : HotspotSettings =
    let configuration = getConfiguration workspace settingsSection

    {
        Since = getConfigurationValue configuration "since" defaultSettings.Since
        MinCommits = getConfigurationValue configuration "minCommits" defaultSettings.MinCommits
        MaxFilesPerCommit = getConfigurationValue configuration "maxFilesPerCommit" defaultSettings.MaxFilesPerCommit
        ExplorerBadges = getConfigurationValue configuration "explorerBadges" defaultSettings.ExplorerBadges
    }

/// Tell the view and the Explorer that what they show has changed.
let private announce (view: View) =
    fire view.Rows null
    fire view.Badges null

/// Show what a reading found.
let private show (view: View) outcome =
    view.State <- stateOf outcome
    view.Decorations <- decorationsOfState view.State
    announce view

/// Read the hotspots of the first workspace folder and show them.
///
/// invariant: a reading that another one overtook while it ran is dropped, so a slow one never replaces
/// the result of a newer one.
let private read (getGrammar: unit -> GrammarContext option) (view: View) : Task<unit> =
    task {
        view.Reading <- view.Reading + 1
        let reading = view.Reading
        view.Root <- Energy.Extension.SarifExport.workspaceRoot ()

        match view.Root, getGrammar () with
        | None, _ -> show view (Error "Open a folder to see its hotspots.")
        | _, None -> show view (Error "Energy State Analyzer is not ready yet. Try again in a moment.")
        | Some root, Some grammar ->
            view.State <- Loading
            announce view

            let! outcome =
                try
                    HotspotsReading.readHotspots grammar root (readSettings ())
                with error ->
                    Task.FromResult(Error(string<exn> error))

            if reading = view.Reading then
                show view outcome
    }

/// Register the view, the Explorer badges, their commands, and what makes them read again.
let register (context: obj) (getGrammar: unit -> GrammarContext option) : unit =
    let view =
        {
            State = NotLoaded
            Root = None
            ExplorerBadges = (readSettings ()).ExplorerBadges
            Decorations = Map.empty
            Reading = 0
            Rows = createEmitter ()
            Badges = createEmitter ()
        }

    let startReading () =
        withViewProgress window viewId (fun () -> read getGrammar view) |> ignore

    registerTreeDataProvider window viewId (treeProvider startReading view)
    |> addSubscription context

    registerFileDecorationProvider window (decorationProvider view)
    |> addSubscription context

    registerCommand commands refreshCommand startReading |> addSubscription context

    registerCommand commands showCommand (fun () -> executeCommand commands containerCommand |> ignore)
    |> addSubscription context

    onDidChangeConfiguration workspace (fun event ->
        if affectsConfiguration event settingsSection then
            view.ExplorerBadges <- (readSettings ()).ExplorerBadges

            if view.State <> NotLoaded then
                startReading ())
    |> addSubscription context

    // A reading is not started until the view is shown, so a repository that moves before then costs nothing.
    let repositoryMoved () =
        if view.State <> NotLoaded then
            startReading ()

    watchRepositoryCommits repositoryMoved
    |> fun registration ->
        task {
            let! watch = registration
            addSubscription context watch
        }
    |> ignore

    addSubscription
        context
        (createObj
            [
                "dispose"
                ==> (fun () ->
                    disposeEmitter view.Rows
                    disposeEmitter view.Badges)
            ])
