// # Triggers
//
// When a tree of the side bar reads the workspace again: a supported file is saved, the workspace folders
// change, or a repository moves to another commit. Each is given time to settle first.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.Triggers

open Fable.Core.JsInterop

open Energy.Extension.Debounce
open Energy.Extension.Grammar
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views

/// How long the repository has to stay at a commit before it is read again, in milliseconds. A rebase
/// moves it many times in quick succession.
let private settleMilliseconds = 1000

/// How long saving has to pause before the workspace is read again, in milliseconds. A reading scans every
/// file that changed, and saving all files at once is one change.
let private saveSettleMilliseconds = 3000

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
let private cancels (debouncer: Debouncer) : obj =
    createObj [ "dispose" ==> (fun () -> cancelPending hostTimers debouncer) ]

/// Call `saved` once saving supported files has paused.
let onSupportedSave (context: obj) (saved: unit -> unit) : unit =
    let saving = createDebouncer ()
    addSubscription context (cancels saving)

    onDidSaveTextDocument workspace (fun document ->
        if Map.containsKey (documentLanguage document) moduleNames then
            schedule hostTimers saveSettleMilliseconds saving saved)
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
