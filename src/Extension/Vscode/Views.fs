// # Views
//
// This narrow VS Code facade exposes what a contributed view and the Explorer's file decorations need:
// change events, the providers of the trees and badges, a view's progress indicator and visibility, the
// workspace folders and their changes, a watch on their files, the path of the editor's `git`, and a watch on
// the current commit of the repositories that hold the folders. Values are native host objects carried through Fable bindings;
// callers supply the appropriate live objects and handle host failures. ../Hotspots/View.fs and
// ../HighEnergyFiles/View.fs own what is shown, and their rows are decided in the Model.fs beside each.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Vscode.Views

open System.Threading.Tasks

open Fable.Core

[<Import("EventEmitter", "vscode")>]
let private eventEmitterConstructor: obj = nativeOnly

[<Import("ThemeColor", "vscode")>]
let private themeColorConstructor: obj = nativeOnly

[<Import("extensions", "vscode")>]
let private extensions: obj = nativeOnly

[<Import("workspace", "vscode")>]
let private workspace: obj = nativeOnly

[<Emit("new $0()")>]
let private construct (constructor: obj) : obj = nativeOnly

/// Create an emitter of change events, which a provider announces its changes with.
let createEmitter () : obj = construct eventEmitterConstructor

/// The event of an emitter, which the host subscribes to.
[<Emit("$0.event")>]
let emitterEvent (emitter: obj) : obj = nativeOnly

/// Announce a change to everyone who subscribed. An absent value means that everything changed.
[<Emit("$0.fire($1)")>]
let fire (emitter: obj) (changed: obj) : unit = nativeOnly

/// Release an emitter.
[<Emit("$0.dispose()")>]
let disposeEmitter (emitter: obj) : unit = nativeOnly

/// Name a color of the current theme, for a decoration.
[<Emit("new $0($1)")>]
let private newThemeColor (constructor: obj) (id: string) : obj = nativeOnly

/// A color of the current theme, by its identifier.
let themeColor (id: string) : obj = newThemeColor themeColorConstructor id

/// Register the provider of the rows of a view, by the view's identifier, and return its registration.
[<Emit("$0.registerTreeDataProvider($1, $2)")>]
let registerTreeDataProvider (hostWindow: obj) (viewId: string) (provider: obj) : obj = nativeOnly

/// Register a provider of the badges and colors the Explorer shows beside files, and return its registration.
[<Emit("$0.registerFileDecorationProvider($1)")>]
let registerFileDecorationProvider (hostWindow: obj) (provider: obj) : obj = nativeOnly

/// Show the progress indicator of a view while the work runs, and return when it has finished.
[<Emit("$0.withProgress({ location: { viewId: $1 } }, () => $2())")>]
let withViewProgress (hostWindow: obj) (viewId: string) (work: unit -> Task<unit>) : Task<unit> = nativeOnly

/// Run a command of the host by its identifier.
[<Emit("$0.executeCommand($1)")>]
let executeCommand (hostCommands: obj) (command: string) : Task<obj> = nativeOnly

/// The workspace folders as the editor lists them: each one's name and filesystem path.
[<Emit("($0.workspaceFolders ?? []).map((folder) => [folder.name, folder.uri.fsPath])")>]
let private folderList (hostWorkspace: obj) : (string * string) array = nativeOnly

/// The workspace folders as the editor lists them: each one's name and filesystem path.
let listWorkspaceFolders () : (string * string) array = folderList workspace

/// Subscribe to the adding and removing of workspace folders and return the disposable subscription.
[<Emit("$0.onDidChangeWorkspaceFolders($1)")>]
let onDidChangeWorkspaceFolders (hostWorkspace: obj) (handler: obj -> unit) : obj = nativeOnly

/// Watch every file of the workspace folders. `written` is called with the path, from its folder and written
/// with `/`, of a file that was created or changed, and `deleted` with that of a file or folder that was
/// deleted. A rename is a deletion and a creation. The result is the disposable watcher.
[<Emit("""(() => {
    const watcher = $0.createFileSystemWatcher('**/*');
    const from = (uri) => $0.asRelativePath(uri, false);
    watcher.onDidCreate((uri) => $1(from(uri)));
    watcher.onDidChange((uri) => $1(from(uri)));
    watcher.onDidDelete((uri) => $2(from(uri)));
    return watcher;
})()""")>]
let watchFiles (hostWorkspace: obj) (written: string -> unit) (deleted: string -> unit) : obj = nativeOnly

/// The path of the `git` the built-in git extension runs, which honors the `git.path` setting; `None`
/// without that extension.
[<Emit("""(async () => {
    try {
        const extension = $0.getExtension('vscode.git');
        if (!extension) return undefined;
        const exports = extension.isActive ? extension.exports : await extension.activate();
        return exports.getAPI(1).git.path || undefined;
    } catch {
        return undefined;
    }
})()""")>]
let private gitPathOf (hostExtensions: obj) : Task<string option> = nativeOnly

/// The path of the editor's `git`; see `gitPathOf`.
let resolvedGitPath () : Task<string option> = gitPathOf extensions

/// Call `onMoved` when the commit changes in a repository that holds one of the folders `folders` gives, as
/// URIs: a commit, a checkout, a pull. The built-in git extension reports it; without that extension nothing is watched. The
/// result is a registration that stops the watch.
///
/// decision: the git extension's own events are used and not a watcher on `.git`, which is not a directory in
/// a worktree or a submodule and is mostly noise.
/// decision: a repository with no `HEAD` has not been read yet, so the first one seen is where it is and not
/// a move.
[<Emit("""(async () => {
    const none = { dispose() {} };
    try {
        const extension = $0.getExtension('vscode.git');
        if (!extension) return none;
        const exports = extension.isActive ? extension.exports : await extension.activate();
        const api = exports.getAPI(1);
        const commits = new Map();
        const subscriptions = [];
        const holdsFolder = (repository) => $1().some(
            (uri) => api.getRepository(uri)?.rootUri.toString() === repository.rootUri.toString());
        const watch = (repository) => {
            const moved = () => {
                const head = repository.state.HEAD;
                if (!head) return false;
                const known = commits.has(repository);
                const before = commits.get(repository);
                commits.set(repository, head.commit);
                return known && before !== head.commit;
            };
            moved();
            subscriptions.push(repository.state.onDidChange(() => {
                if (moved() && holdsFolder(repository)) $2();
            }));
        };
        api.repositories.forEach(watch);
        subscriptions.push(api.onDidOpenRepository(watch));
        return { dispose() { subscriptions.forEach((subscription) => subscription.dispose()); } };
    } catch {
        return none;
    }
})()""")>]
let private watchCommits (hostExtensions: obj) (folders: unit -> obj array) (onMoved: unit -> unit) : Task<obj> =
    nativeOnly

/// Watch the commit of the repositories that hold folders; see `watchCommits`.
let watchRepositoryCommits (folders: unit -> obj array) (onMoved: unit -> unit) : Task<obj> =
    watchCommits extensions folders onMoved

/// Contribute the provider of a view and return the view, which tells whether it is in sight.
[<Emit("$0.createTreeView($1, { treeDataProvider: $2 })")>]
let createTreeView (hostWindow: obj) (viewId: string) (provider: obj) : obj = nativeOnly

/// Whether a view is in sight.
[<Emit("$0.visible")>]
let isVisible (view: obj) : bool = nativeOnly

/// Call `changed` when a view comes into sight or goes out of it, and return the disposable subscription.
[<Emit("$0.onDidChangeVisibility(() => $1())")>]
let onDidChangeVisibility (view: obj) (changed: unit -> unit) : obj = nativeOnly

/// The paths of the files open in the editor's tabs; of a comparison, the file that is edited.
[<Emit("""$0.tabGroups.all.flatMap((group) => group.tabs)
    .map((tab) => tab.input?.uri ?? tab.input?.modified)
    .filter((uri) => uri?.scheme === 'file')
    .map((uri) => uri.fsPath)""")>]
let openFilePaths (hostWindow: obj) : string array = nativeOnly

/// Subscribe to the opening and closing of tabs and return the disposable subscription.
[<Emit("$0.tabGroups.onDidChangeTabs(() => $1())")>]
let onDidChangeTabs (hostWindow: obj) (handler: unit -> unit) : obj = nativeOnly

/// Show a short text beside the title of a view.
[<Emit("$0.description = $1")>]
let setDescription (view: obj) (text: string) : unit = nativeOnly
