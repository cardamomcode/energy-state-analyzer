// # View
//
// The hotspots view and the Explorer badges: files that change often and score badly, ranked by commits
// times score. Every workspace folder is read when the view is first shown, when the reader asks, when its
// settings change, when the workspace folders change, when a repository moves to another commit, and a few
// seconds after a supported file is saved (unless `refreshOnSave` is off); never on a keystroke, as findings
// of unsaved edits would be ranked against history they are not part of. Reading scans a folder on disk
// (WorkspaceScan.fs, which analyzes only the files that changed since the last reading), runs `git`
// (Hotspots/History.fs), and has the hotspots module rank the two. Failures show in the view as a row and
// never as a notification.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.View

open System.Threading.Tasks

open Fable.Core.JsInterop

open Energy.Extension.Debounce
open Energy.Extension.Grammar
open Energy.Extension.Hotspots.Model
open Energy.Extension.Hotspots.Providers
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Presentation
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

/// The view's settings as the editor holds them now.
let private readSettings () : HotspotSettings =
    let configuration = getConfiguration workspace settingsSection

    {
        Since = getConfigurationValue configuration "since" defaultSettings.Since
        MinCommits = getConfigurationValue configuration "minCommits" defaultSettings.MinCommits
        MaxFilesPerCommit = getConfigurationValue configuration "maxFilesPerCommit" defaultSettings.MaxFilesPerCommit
        ExplorerBadges = getConfigurationValue configuration "explorerBadges" defaultSettings.ExplorerBadges
        RefreshOnSave = getConfigurationValue configuration "refreshOnSave" defaultSettings.RefreshOnSave
    }

/// The workspace folders as the editor lists them now.
let private foldersOf () : Folder list =
    listWorkspaceFolders ()
    |> Array.map (fun (name, root) -> { Name = name; Root = root })
    |> Array.toList

/// Tell the view and the Explorer that what they show has changed.
let private announce (view: View) =
    fire view.Rows null
    fire view.Badges null

/// What a folder shows while it is read: what it showed before, or that it is being read.
///
/// decision: a reading that is repeated keeps the earlier rows in place until it has something to replace
/// them with, so that a refresh after a save does not make the view blink.
let private whileReading (view: View) (folder: Folder) : FolderView =
    match view.Phase with
    | Showing shown ->
        shown
        |> List.tryFind (fun earlier -> earlier.Folder.Root = folder.Root)
        |> Option.defaultValue (folderView folder Loading)
    | NotStarted -> folderView folder Loading

/// Show what a reading of one folder found, leaving the other folders as they are.
let private showFolder (view: View) (reading: FolderView) =
    match view.Phase with
    | Showing folders ->
        view.Phase <-
            Showing(
                folders
                |> List.map (fun folder ->
                    if folder.Folder.Root = reading.Folder.Root then
                        reading
                    else
                        folder)
            )
    | NotStarted -> ()

    announce view

/// Read one folder's hotspots.
///
/// invariant: a reading that throws or rejects is shown as a row, so the view never stays on the message
/// that it is reading.
let private readFolder cache grammar (folder: Folder) : Task<FolderView> =
    task {
        let! outcome =
            task {
                try
                    return! Reading.readHotspots cache grammar folder.Root (readSettings ())
                with error ->
                    return Error(string<exn> error)
            }

        return folderView folder (stateOf outcome)
    }

/// Read the hotspots of every workspace folder and show them, each as soon as it is read.
let private read cache (getGrammar: unit -> GrammarContext option) (view: View) : Task<unit> =
    task {
        let folders = foldersOf ()
        view.Phase <- Showing(folders |> List.map (whileReading view))
        announce view

        match getGrammar () with
        | None ->
            for folder in folders do
                showFolder
                    view
                    (folderView folder (Unavailable "Energy State Analyzer is not ready yet. Try again in a moment."))
        | Some grammar ->
            for folder in folders do
                let! reading = readFolder cache grammar folder
                showFolder view reading
    }

/// How long the repository has to stay at a commit before it is read again, in milliseconds. A rebase
/// moves it many times in quick succession.
let private settleMilliseconds = 1000

/// How long saving has to pause before the hotspots are read again, in milliseconds. A reading scans every
/// file that changed, and saving all files at once is one change.
let private saveSettleMilliseconds = 3000

/// The workspace folders as the host names them.
let private folderUris () : obj array =
    foldersOf ()
    |> List.map (fun folder -> uriFromFilePath folder.Root)
    |> List.toArray

/// Register the view, the Explorer badges, their commands, and what makes them read again.
let register (context: obj) (getGrammar: unit -> GrammarContext option) : unit =
    let view =
        {
            Phase = NotStarted
            ExplorerBadges = (readSettings ()).ExplorerBadges
            Rows = createEmitter ()
            Badges = createEmitter ()
        }

    let cache = Energy.Extension.WorkspaceScan.createCache ()

    // invariant: one reading runs at a time, so a slow one never replaces the result of a newer one.
    let requestReading =
        coalesce (fun () -> withViewProgress window viewId (fun () -> read cache getGrammar view))

    let startReading () =
        // The view asks for its rows again while the progress indicator is still starting.
        if view.Phase = NotStarted then
            view.Phase <- Showing(foldersOf () |> List.map (fun folder -> folderView folder Loading))

        requestReading ()

    let settling = createDebouncer ()
    let saving = createDebouncer ()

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
            fire view.Badges null

            if view.Phase <> NotStarted then
                startReading ())
    |> addSubscription context

    // A reading is not started until the view is shown, so what changes before then costs nothing.
    onDidChangeWorkspaceFolders workspace (fun _ ->
        if view.Phase <> NotStarted then
            startReading ())
    |> addSubscription context

    onDidSaveTextDocument workspace (fun document ->
        if
            view.Phase <> NotStarted
            && (readSettings ()).RefreshOnSave
            && Map.containsKey (documentLanguage document) moduleNames
        then
            schedule hostTimers saveSettleMilliseconds saving startReading)
    |> addSubscription context

    let repositoryMoved () =
        if view.Phase <> NotStarted then
            schedule hostTimers settleMilliseconds settling startReading

    watchRepositoryCommits folderUris repositoryMoved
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
                    cancelPending hostTimers settling
                    cancelPending hostTimers saving
                    disposeEmitter view.Rows
                    disposeEmitter view.Badges)
            ])
