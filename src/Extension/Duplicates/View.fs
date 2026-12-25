// # View
//
// The duplicates view: the code of a workspace folder that is written in several places, the group that
// repeats the most first. Opening a group shows its copies, and choosing a copy shows its lines. Like the
// high energy files view it compares a small workspace folder whole and a large one by the packages of the
// files that are open (Scoping/Scope.fs), reads only while it is in sight, and needs no git repository.
// Unlike it, nothing is kept between readings: whether a piece of code is a copy depends on every other
// file, so each reading reads and compares all files in scope. A folder whose comparison is slow is
// therefore compared again only when the reader asks; the header then says that the list is out of date.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.View

open System.Threading.Tasks

open Energy.Extension.Debounce
open Energy.Extension.Duplicates.Model
open Energy.Extension.Duplicates.Reading
open Energy.Extension.Grammar
open Energy.Extension.Scoping.Cover
open Energy.Extension.Tree
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace

/// The identifier of the view, as the extension's manifest contributes it.
let private viewId = "energyStateAnalyzer.duplicates"

/// The command that compares the files again.
let private refreshCommand = "energy-state-analyzer.refreshDuplicates"

/// The settings section of the extension: its checks do not change the list, but whether test files are
/// included does.
let private analysisSection = "energyStateAnalyzer"

/// How long a reading may take, in milliseconds, for the view to repeat it without being asked.
///
/// decision: a module compares its files in one call that the editor waits for (Compare.fs), so a reading
/// that takes longer than this would hold the editor after every save. Most folders are compared in well
/// under a second; a folder of very large files can take several.
let private quickReading = 1000.0

/// What the header says when the files changed after a slow reading.
let private outOfDate = "out of date · refresh to compare again"

/// What the view holds.
type private View =
    {
        /// `None` until the view is first shown.
        mutable Folders: FolderDuplicates list option
        /// Whether something changed while the view was hidden.
        mutable Stale: bool
        /// Whether the last reading took longer than `quickReading`.
        mutable Slow: bool
        /// The scopes the last reading covered, as the header names them.
        mutable Scope: string
        Rows: obj
    }

/// Read one folder.
///
/// invariant: a reading that throws or rejects is shown as a row, so the view never stays on the message
/// that it is comparing.
let private readOne grammar (folder: Folder) : Task<FolderState> =
    task {
        try
            return! readFolder grammar folder.Root
        with error ->
            return Unavailable(string<exn> error)
    }

/// Compare the files of every workspace folder and show them, each as soon as it is read.
///
/// decision: a repeated reading keeps the earlier rows until it has something to replace them with.
let private read (getGrammar: unit -> GrammarContext option) (view: View) : Task<unit> =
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
                | Some grammar -> readOne grammar folder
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

        view.Scope <-
            defaultArg view.Folders []
            |> List.choose (fun shown ->
                match shown.State with
                | Found found -> Some found.Cover
                | Loading
                | Unavailable _ -> None)
            |> scopeOf
    }

/// Register the view, its command, and what makes it compare again.
let register (context: obj) (getGrammar: unit -> GrammarContext option) : unit =
    let view =
        {
            Folders = None
            Stale = false
            Slow = false
            Scope = ""
            Rows = createEmitter ()
        }

    let mutable tree: obj = null

    // invariant: one reading runs at a time, so a slow one never replaces the result of a newer one.
    let requestReading =
        coalesce (fun () ->
            withViewProgress window viewId (fun () ->
                task {
                    let watch = System.Diagnostics.Stopwatch.StartNew()
                    do! read getGrammar view
                    view.Slow <- watch.Elapsed.TotalMilliseconds > quickReading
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

    // A reading is not started until the view is shown, so a reader who never opens it pays nothing.
    let rowsHeldBy (key: string option) =
        if view.Folders.IsNone then
            startReading ()

        rowsAt (defaultArg view.Folders []) key

    tree <- createTreeView window viewId (Items.providerOf view.Rows rowsHeldBy)
    addSubscription context tree
    addSubscription context view.Rows

    let changed () =
        if view.Folders.IsSome then
            if isVisible tree then
                startReading ()
            else
                view.Stale <- true

    // decision: what changes by itself, a file, the open files, the commit, repeats only a quick reading.
    // After a slow one the header says that the list is out of date, and the reader decides when to wait.
    let changedByItself () =
        if view.Slow && view.Folders.IsSome then
            setDescription tree outOfDate
        else
            changed ()

    onDidChangeVisibility tree (fun () ->
        if view.Stale && isVisible tree then
            startReading ())
    |> addSubscription context

    registerCommand commands refreshCommand startReading |> addSubscription context
    Triggers.onScopeChanged context changedByItself
    Triggers.onFilesChanged context changedByItself
    Triggers.onWorkspaceMoved context changedByItself

    onDidChangeConfiguration workspace (fun event ->
        if affectsConfiguration event analysisSection then
            changed ())
    |> addSubscription context
