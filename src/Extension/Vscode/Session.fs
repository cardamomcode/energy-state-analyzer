// # Session
//
// This narrow VS Code facade exposes what an activation keeps and shows outside its views: the workspace's kept
// state, a context key, and a status bar entry. Values are native host objects carried through Fable bindings;
// callers supply the appropriate live objects and handle host failures. ../RuleFocus/Command.fs is its
// caller.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Vscode.Session

open Fable.Core

/// The texts kept for the workspace under a key; none when nothing was kept.
[<Emit("$0.workspaceState.get($1, [])")>]
let workspaceState (extensionContext: obj) (key: string) : string array = nativeOnly

/// Keep texts for the workspace under a key, for later sessions; this wrapper does not await the write.
[<Emit("$0.workspaceState.update($1, $2)")>]
let updateWorkspaceState (extensionContext: obj) (key: string) (values: string array) : unit = nativeOnly

/// Set a context key, which the `when` clauses of the manifest read.
[<Emit("$0.executeCommand('setContext', $1, $2)")>]
let setContext (hostCommands: obj) (key: string) (value: bool) : unit = nativeOnly

/// Create a status bar entry that runs a command when it is selected. It is out of sight until shown, and
/// the caller disposes it.
[<Emit("Object.assign($0.createStatusBarItem(), { command: $1 })")>]
let createStatusEntry (hostWindow: obj) (command: string) : obj = nativeOnly

/// What a status bar entry says, and what it says when pointed at.
type StatusText = { Text: string; Tooltip: string }

/// Bring a status bar entry into sight with what it says.
[<Emit("((said) => Object.assign($0, { text: said.Text, tooltip: said.Tooltip }).show())($1)")>]
let showStatus (entry: obj) (said: StatusText) : unit = nativeOnly

/// Take a status bar entry out of sight.
[<Emit("$0.hide()")>]
let hideStatus (entry: obj) : unit = nativeOnly
