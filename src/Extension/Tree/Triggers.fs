// # Triggers
//
// When a tree of the side bar reads the workspace again: a file that a scan depends on changes on disk, the
// workspace folders change, or a repository moves to another commit. Each is given time to settle first.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.Triggers

open Fable.Core.JsInterop

open Energy.Extension.Debounce
open Energy.Extension.Scoping.Editor
open Energy.Extension.Tree.Changes
open Energy.Extension.Vscode.Host
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views
open Energy.Extension.Vscode.Workspace

/// How long the repository has to stay at a commit before it is read again, in milliseconds. A rebase
/// moves it many times in quick succession.
let private settleMilliseconds = 1000

/// How long writing to files has to pause before the workspace is read again, in milliseconds. A reading
/// scans every file that changed, and saving all files at once is one change.
let private fileSettleMilliseconds = 3000

/// The settings section that says whether changed files start a reading, of both views.
///
/// decision: the setting keeps its name from when only the hotspots view read on a save, so that a reader
/// who turned it off stays heard.
let private refreshSection = "energyStateAnalyzer.hotspots"

/// What `refreshOnSave` is when the editor holds no value.
let private refreshesByDefault = true

/// The workspace folders as the editor lists them now.
let foldersOf () : Folder list =
    listWorkspaceFolders ()
    |> Array.map (fun (name, root) -> { Name = name; Root = root })
    |> Array.toList

/// The workspace folders as the host names them.
let private folderUris () : obj array =
    foldersOf ()
    |> List.map (fun folder -> uriFromFilePath folder.Root)
    |> List.toArray

/// A disposable that cancels what a debouncer has pending.
let cancels (debouncer: Debouncer) : obj =
    createObj [ "dispose" ==> (fun () -> cancelPending hostTimers debouncer) ]

/// Call `changed` once changes to the files a scan depends on have paused, unless `refreshOnSave` is off.
/// Saves, deletions, renames, discarded changes and writes by other programs are all seen.
let onFilesChanged (context: obj) (changed: unit -> unit) : unit =
    let settling = createDebouncer ()
    addSubscription context (cancels settling)

    let report (matters: string -> bool) (path: string) =
        let refreshes =
            getConfigurationValue (getConfiguration workspace refreshSection) "refreshOnSave" refreshesByDefault

        if refreshes && matters path then
            schedule hostTimers fileSettleMilliseconds settling changed

    watchFiles workspace (report changedByWriting) (report changedByDeleting)
    |> addSubscription context

/// How long the open files have to stay as they are before a scope is read again, in milliseconds.
let private tabSettleMilliseconds = 500

/// The directories of the open files as they are now.
let openedDirectories () : string list = openDirectories ()

/// Call `changed` once the directories of the open files are others, as they decide the scope of a large
/// workspace folder.
let onScopeChanged (context: obj) (changed: unit -> unit) : unit =
    let settling = createDebouncer ()
    addSubscription context (cancels settling)
    let mutable opened = openDirectories ()

    onDidChangeTabs window (fun () ->
        schedule hostTimers tabSettleMilliseconds settling (fun () ->
            let now = openDirectories ()

            if now <> opened then
                opened <- now
                changed ()))
    |> addSubscription context

/// Call `moved` when the files of the workspace were replaced: a folder was added or removed, or a
/// repository that holds one went to another commit.
let onWorkspaceMoved (context: obj) (moved: unit -> unit) : unit =
    let settling = createDebouncer ()
    addSubscription context (cancels settling)

    onDidChangeWorkspaceFolders workspace (fun _ -> moved ())
    |> addSubscription context

    let registration =
        watchRepositoryCommits folderUris (fun () -> schedule hostTimers settleMilliseconds settling moved)

    task {
        let! watch = registration
        addSubscription context watch
    }
    |> ignore
