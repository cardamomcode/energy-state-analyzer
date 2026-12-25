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
open Energy.Extension.Duplicates.Pace
open Energy.Extension.Duplicates.Reading
open Energy.Extension.Grammar
open Energy.Extension.Tree
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace

/// The identifier of the view, as the extension's manifest contributes it.
let private viewId = "energyStateAnalyzer.duplicates"

/// The command that compares the files again.
let private refreshCommand = "energy-state-analyzer.refreshDuplicates"

/// What the header says when the files changed after a slow reading.
let private outOfDate = "out of date · refresh to compare again"

/// What the view holds.
type private View =
    {
        /// `None` until the view is first shown.
        mutable Folders: FolderDuplicates list option
        /// Whether something changed while the view was hidden.
        mutable Stale: bool
        /// Whether a reading is running, and else how long the last one held the editor (Pace.fs).
        mutable Readings: Readings
        /// Whether something changed by itself while a reading was running, which that reading may have
        /// missed.
        mutable ChangedMeanwhile: bool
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

        view.Scope <- scopesOf (defaultArg view.Folders [])
    }

/// Register the view, its command, and what makes it compare again.
let register (context: obj) (getGrammar: unit -> GrammarContext option) : unit =
    let view =
        {
            Folders = None
            Stale = false
            Readings = Ended Quick
            ChangedMeanwhile = false
            Scope = ""
            Rows = createEmitter ()
        }

    let mutable tree: obj = null

    // What follows a reading that a change came during. It is set below, where what a change does is
    // defined, since that starts the reading this follows.
    let mutable follow: Reaction -> unit = ignore

    // invariant: one reading runs at a time, so a slow one never replaces the result of a newer one.
    // invariant: a change that came while a reading ran is answered when the reading ends (Pace.fs), so
    // the header never names a list as current that may have missed the change.
    let requestReading =
        coalesce (fun () ->
            withViewProgress window viewId (fun () ->
                task {
                    let before = view.Readings
                    view.Readings <- Running

                    try
                        do! read getGrammar view
                        view.Readings <- Ended(paceOf (defaultArg view.Folders []))
                        setDescription tree view.Scope
                    finally
                        // A reading that failed says nothing of how long one takes.
                        if view.Readings = Running then
                            view.Readings <- before

                    if view.ChangedMeanwhile then
                        view.ChangedMeanwhile <- false
                        follow (reactionTo view.Readings)
                }))

    let startReading () =
        view.Stale <- false
        // The reading that is asked for starts after the one that runs, and so misses nothing so far.
        view.ChangedMeanwhile <- false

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
    follow <-
        function
        | CompareAgain -> changed ()
        | SayOutOfDate -> setDescription tree outOfDate
        | DecideAfterReading -> view.ChangedMeanwhile <- true

    let changedByItself () =
        if view.Folders.IsSome then
            follow (reactionTo view.Readings)

    onDidChangeVisibility tree (fun () ->
        if view.Stale && isVisible tree then
            startReading ())
    |> addSubscription context

    registerCommand commands refreshCommand startReading |> addSubscription context
    // Other open files change the list only where a folder is compared by their scopes (Pace.fs).
    Triggers.onScopeChanged context (fun () ->
        if scopeDecides (defaultArg view.Folders []) then
            changedByItself ())

    Triggers.onFilesChanged context changedByItself
    Triggers.onWorkspaceMoved context changedByItself

    onDidChangeConfiguration workspace (fun event ->
        if settingsOfTheList |> List.exists (affectsConfiguration event) then
            changed ())
    |> addSubscription context
