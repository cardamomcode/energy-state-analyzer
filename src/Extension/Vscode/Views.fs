// # Views
//
// This narrow VS Code facade exposes what a contributed view and the Explorer's file decorations need:
// change events, the two providers, the progress indicator on a view, and a watch on a repository's
// current commit. Values are native host objects carried through Fable bindings; callers supply the
// appropriate live objects and handle host failures. ../HotspotsView.fs owns what is shown, and the pure
// rows and badges are decided in ../HotspotsModel.fs.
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

/// Call `onMoved` when the commit a repository is at changes: a commit, a checkout, a pull. The built-in
/// git extension reports it; without that extension nothing is watched. The result is a registration that
/// stops the watch.
///
/// decision: the git extension's own events are used and not a watcher on `.git`, which is not a directory in
/// a worktree or a submodule and is mostly noise.
[<Emit("""(async () => {
    const none = { dispose() {} };
    try {
        const extension = $0.getExtension('vscode.git');
        if (!extension) return none;
        const exports = extension.isActive ? extension.exports : await extension.activate();
        const api = exports.getAPI(1);
        const commits = new Map();
        const subscriptions = [];
        const watch = (repository) => {
            commits.set(repository, repository.state.HEAD?.commit);
            subscriptions.push(repository.state.onDidChange(() => {
                const commit = repository.state.HEAD?.commit;
                if (commits.get(repository) !== commit) {
                    commits.set(repository, commit);
                    $1();
                }
            }));
        };
        api.repositories.forEach(watch);
        subscriptions.push(api.onDidOpenRepository(watch));
        return { dispose() { subscriptions.forEach((subscription) => subscription.dispose()); } };
    } catch {
        return none;
    }
})()""")>]
let private watchCommits (hostExtensions: obj) (onMoved: unit -> unit) : Task<obj> = nativeOnly

/// Watch the commit of every repository the editor has open; see `watchCommits`.
let watchRepositoryCommits (onMoved: unit -> unit) : Task<obj> = watchCommits extensions onMoved
