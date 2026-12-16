// # History
//
// Reads what the hotspots module asks of git: where the workspace folder is in its repository, the log of
// a window of history, and the revisions the repository asks not to count. The module says which `git log`
// to run and ranks its output (crates/esa-core/src/report/history.rs); this file only runs `git` and reads
// a file, so a history is read the same way as by the command line. It runs `git` without blocking the
// editor.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.History

open System.Threading.Tasks

open Fable.Core
open Fable.Core.JsInterop

open Energy.Core.FsPath
open Energy.Core.NodeInterop
open Energy.Core.Paths
open Energy.Extension.Hotspots.Requests

/// What the log of a window of history is ranked with.
type History =
    {
        Log: string
        /// The path from the repository's root to the workspace folder, ending in `/`; empty at the root.
        Prefix: string
        /// The text of `.git-blame-ignore-revs`, or empty when the repository has none.
        IgnoredRevisions: string
    }

/// Where a workspace folder is in its repository.
type Checkout = { Prefix: string; Root: string }

/// The file that lists revisions that are not to be counted, as `git blame` reads it.
let private ignoreRevisionsFile = ".git-blame-ignore-revs"

/// What `git rev-parse` writes for a yes.
let private yes = "true"

/// The most output of `git` that is read. A year of a large repository is tens of megabytes.
///
/// decision: well below the longest string Node can hold, about 512 MiB, because the log is sent on to the
/// hotspots module inside a JSON request, which is longer than the log.
let private maxBuffer = 256 * 1024 * 1024

/// The error code of a command that wrote more than `maxBuffer`.
let private tooMuchOutput = "ERR_CHILD_PROCESS_STDIO_MAXBUFFER"

[<Import("execFile", "node:child_process")>]
let private execFile: obj = nativeOnly

/// Run `git` in a directory without blocking: whether it succeeded, and what it wrote.
[<Emit("""new Promise((resolve) => $0($1, $2, { cwd: $3, encoding: 'utf8', maxBuffer: $4 },
    (error, stdout, stderr) => resolve({ ok: !error, code: String(error?.code ?? ''), stdout: stdout ?? '', stderr: String(stderr ?? '') })))""")>]
let private runGit
    (execFile: obj)
    (git: string)
    (arguments: string array)
    (directory: string)
    (maxBuffer: int)
    : Task<obj> =
    nativeOnly

/// Whether the editor runs on Windows.
[<Emit("process.platform === 'win32'")>]
let isWindows () : bool = nativeOnly

/// The `git` to run, given the one the editor's git extension resolved.
///
/// decision: a bare `git` is never run on Windows. The lookup there searches the working directory before
/// `PATH`, so a `git.exe` committed to the workspace would be run in place of the installed one.
let gitCommand (onWindows: bool) (resolved: string option) : Result<string, string> =
    match resolved with
    | Some path -> Ok path
    | None when onWindows -> Error "Enable the built-in Git extension to see hotspots."
    | None -> Ok "git"

/// The arguments that ask where a directory is in its repository.
let private checkoutArguments =
    [|
        "rev-parse"
        "--is-inside-work-tree"
        "--is-shallow-repository"
        "--show-prefix"
        "--show-toplevel"
    |]

/// Where a directory is in its repository, from what `git rev-parse` wrote for `checkoutArguments`.
///
/// decision: a shallow clone is refused. A CI checkout of one commit has no history, and a ranking built from
/// it would say that nothing ever changes, which reads as good news.
let checkoutOf (output: string) : Result<Checkout, string> =
    match output.Split '\n' |> Array.map _.Trim() with
    | [| answer; shallow; _; _; _ |] when answer = yes && shallow = yes ->
        Error "This is a shallow clone, so it has no history to read. Fetch the full history to see hotspots."
    | [| answer; _; prefix; root; _ |] when answer = yes -> Ok { Prefix = prefix; Root = root }
    | _ -> Error "This folder is not in a git repository with a working tree."

/// How a run of `git` failed: its error code, and what it wrote to standard error.
type GitFailed = { Code: string; Said: string }

/// A failure of `git`, in words for the reader.
let gitFailure (failed: GitFailed) : string =
    if failed.Code = tooMuchOutput then
        "The git history is too large to read. Set energyStateAnalyzer.hotspots.since to a shorter window."
    elif failed.Said.Trim() = "" then
        "git could not be run here."
    else
        "git failed: " + failed.Said.Trim()

/// The text of a file, or empty when it cannot be read.
///
/// decision: a missing or unreadable file lists no revisions. It is a convenience a repository may not have.
let private textOrEmpty (path: Path) : string =
    readFileSyncSafe path (Encoding "utf8") |> Result.defaultValue ""

/// The `git` that is run, and the directory it is run in.
type private Runner = { Git: string; Directory: string }

/// Run one `git` command: what it wrote, or why it failed.
let private output (runner: Runner) (arguments: string array) : Task<Result<string, string>> =
    task {
        let! result = runGit execFile runner.Git arguments runner.Directory maxBuffer

        if result?ok then
            return Ok result?stdout
        else
            return
                Error(
                    gitFailure
                        {
                            Code = result?code
                            Said = result?stderr
                        }
                )
    }

/// Read the history of a workspace folder with the `git` arguments the hotspots module gave. `checkWindow`
/// judges what `git` wrote for the window before the log is read. `resolvedGit` is the path of the editor's
/// `git`, when it has one.
///
/// invariant: nothing is read of the repository but what `git` prints for these commands.
let read
    (resolvedGit: string option)
    (workspaceDir: string)
    (arguments: GitArguments)
    (checkWindow: string -> Result<unit, string>)
    : Task<Result<History, string>> =
    task {
        match gitCommand (isWindows ()) resolvedGit with
        | Error reason -> return Error reason
        | Ok git ->
            let run = output { Git = git; Directory = workspaceDir }

            let! checkout = run checkoutArguments

            match checkout |> Result.bind checkoutOf with
            | Error reason -> return Error reason
            | Ok located ->
                let! window = run (List.toArray arguments.Window)

                match window |> Result.bind checkWindow with
                | Error reason -> return Error reason
                | Ok() ->
                    let! log = run (List.toArray arguments.Log)

                    return
                        log
                        |> Result.map (fun text ->
                            {
                                Log = text
                                Prefix = located.Prefix
                                IgnoredRevisions =
                                    textOrEmpty (joinPath (Path located.Root) (Path ignoreRevisionsFile))
                            })
    }
