// # View
//
// The high energy files view: the files with findings, highest score first. A small workspace folder is
// ranked whole, and a large one by the packages of the files that are open (Scope.fs). It reads only while it
// is in sight: what changes while it is hidden is read when it is shown again. It shares the cache of scans
// with the hotspots view, and needs no git repository.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.View

open System.Threading.Tasks

open Energy.Extension.Debounce
open Energy.Extension.Grammar
open Energy.Extension.Tree
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace
open Energy.Extension.HighEnergyFiles.Editor
open Energy.Extension.HighEnergyFiles.Model
open Energy.Extension.HighEnergyFiles.Reading

/// The identifier of the view, as the extension's manifest contributes it.
let private viewId = "energyStateAnalyzer.highEnergyFiles"

/// The command that scans the files again.
let private refreshCommand = "energy-state-analyzer.refreshHighEnergyFiles"

/// The settings section of the extension, whose checks decide what is found.
let private settingsSection = "energyStateAnalyzer"

/// What the view holds.
type private View =
    {
        /// `None` until the view is first shown.
        mutable Folders: FolderFiles list option
        /// Whether something changed while the view was hidden.
        mutable Stale: bool
        /// The scopes the last reading covered, as the header names them.
        mutable Scope: string
        /// The directories of the open files at the last reading.
        mutable Opened: string list
        Rows: obj
    }

/// Read one folder.
///
/// invariant: a scan that throws or rejects is shown as a row, so the view never stays on the message that
/// it is scanning.
let private readOne cache grammar (folder: Folder) : Task<FolderState> =
    task {
        try
            return! readFolder cache grammar folder.Root
        with error ->
            return Unavailable(string<exn> error)
    }

/// Scan every workspace folder and show them, each as soon as it is read.
///
/// decision: a repeated scan keeps the earlier rows until it has something to replace them with.
let private read cache (getGrammar: unit -> GrammarContext option) (view: View) : Task<unit> =
    task {
        let folders = Triggers.foldersOf ()
        let earlier = defaultArg view.Folders []

        view.Folders <-
            folders
            |> List.map (fun folder ->
                earlier
                |> List.tryFind (fun shown -> shown.Folder.Root = folder.Root)
                |> Option.defaultValue { Folder = folder; State = Loading })
            |> Some

        fire view.Rows null

        for folder in folders do
            let! state =
                match getGrammar () with
                | Some grammar -> readOne cache grammar folder
                | None -> Task.FromResult(Unavailable "Energy State Analyzer is not ready yet. Try again in a moment.")

            view.Folders <-
                view.Folders
                |> Option.map (
                    List.map (fun shown ->
                        if shown.Folder.Root = folder.Root then
                            { shown with State = state }
                        else
                            shown)
                )

            fire view.Rows null

        view.Scope <- defaultArg view.Folders [] |> List.map _.State |> scopeOf
    }

/// How long the open files have to stay as they are before the scope is read again, in milliseconds.
let private tabSettleMilliseconds = 500

/// Register the view, its command, and what makes it scan again.
let register (context: obj) cache (getGrammar: unit -> GrammarContext option) : unit =
    let view =
        {
            Folders = None
            Stale = false
            Scope = ""
            Opened = []
            Rows = createEmitter ()
        }

    let mutable tree: obj = null

    // invariant: one reading runs at a time, so a slow one never replaces the result of a newer one.
    let requestReading =
        coalesce (fun () ->
            withViewProgress window viewId (fun () ->
                task {
                    view.Opened <- openDirectories ()
                    do! read cache getGrammar view
                    setDescription tree view.Scope
                }))

    let startReading () =
        view.Stale <- false

        // The view asks for its rows again while the progress indicator is still starting.
        if view.Folders.IsNone then
            view.Folders <-
                Triggers.foldersOf ()
                |> List.map (fun folder -> { Folder = folder; State = Loading })
                |> Some

        requestReading ()

    let rowsAt (root: string option) =
        if view.Folders.IsNone then
            startReading ()

        let sections = sectionsOf (defaultArg view.Folders [])

        match root with
        | None -> topOf "Open a folder to see its high energy files." sections
        | Some folder -> insideOf folder sections

    tree <- createTreeView window viewId (Items.providerOf view.Rows rowsAt)
    addSubscription context tree
    addSubscription context view.Rows

    let changed () =
        if view.Folders.IsSome then
            if isVisible tree then
                startReading ()
            else
                view.Stale <- true

    onDidChangeVisibility tree (fun () ->
        if view.Stale && isVisible tree then
            startReading ())
    |> addSubscription context

    let settling = createDebouncer ()
    addSubscription context (Triggers.cancels settling)

    onDidChangeTabs window (fun () ->
        schedule hostTimers tabSettleMilliseconds settling (fun () ->
            if view.Opened <> openDirectories () then
                changed ()))
    |> addSubscription context

    registerCommand commands refreshCommand startReading |> addSubscription context
    Triggers.onFilesChanged context changed
    Triggers.onWorkspaceMoved context changed

    onDidChangeConfiguration workspace (fun event ->
        if affectsConfiguration event settingsSection then
            changed ())
    |> addSubscription context
