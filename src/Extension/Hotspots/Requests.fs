// # Requests
//
// How the hotspots module is asked: the JSON requests, and the types its responses are read into
// (Exchange.fs). The ranking itself is the module's (crates/esa-wasm/src/hotspots.rs), the same code the
// command line runs. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.Requests

open Fable.Core
open Fable.Core.JsInterop

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.Scoping.Cover
open Energy.Extension.WorkspaceAnalysis

/// A finding as the module is told of it and tells of it: the names of its type and severity.
type Finding = { Type: string; Severity: string }

/// One file that changes often and scores badly.
type Hotspot =
    {
        /// The path from the workspace folder, written with `/`.
        FilePath: string
        Commits: int
        LinesChanged: int
        Score: int
        /// Commits times score: what files are ranked by.
        Weight: int
        TopFinding: Finding
    }

/// The hotspots of a workspace folder, heaviest first, and the window of history they come from.
type HotspotReport =
    {
        Since: string
        MinCommits: int
        CommitsRead: int
        CommitsSkipped: int
        Hotspots: Hotspot list
        /// The files the scan could not analyze, which the ranking leaves out. The host fills it: the
        /// module never sees these files.
        Skipped: SkippedFile list
        /// How much of the folder was analyzed. The host fills it too.
        Cover: Cover
    }

/// A scanned file as the module is told of it: its path from the workspace folder and its findings.
type ScannedFile =
    { File: string; Findings: Finding list }

/// Everything the module needs to rank files.
type RankInput =
    {
        Since: string
        /// The output of the `git log` the module asked for.
        Log: string
        /// The path from the repository's root to the workspace folder, ending in `/`; empty at the root.
        Prefix: string
        /// The text of `.git-blame-ignore-revs`, or empty.
        IgnoredRevisions: string
        MinCommits: int
        MaxFilesPerCommit: int
        Files: ScannedFile list
    }

/// The arguments of the `git` commands the module asks for.
type GitArguments =
    {
        /// Asks how `git` reads the window.
        Window: string list
        Log: string list
    }

/// What the module is asked about the window.
type WindowCheck =
    {
        Since: string
        /// What `git` wrote for the window arguments.
        Output: string
        /// The time in whole seconds since the Unix epoch.
        Now: float
    }

/// A file's findings as the module is told of them.
let scannedFileOf (result: FileResult) : ScannedFile =
    {
        File = result.FilePath
        Findings =
            result.Violations
            |> List.map (fun violation ->
                {
                    Type = violationTypeName violation.Type
                    Severity = severityName violation.Severity
                })
    }

/// A finding as the module's request spells it.
let private findingJson (finding: Finding) : obj =
    createObj [ "type" ==> finding.Type; "severity" ==> finding.Severity ]

/// The request that asks for the arguments to give `git`.
let argumentsRequest (since: string) : string =
    createObj [ "action" ==> "logArguments"; "since" ==> since ]
    |> Fable.Core.JS.JSON.stringify

/// The request that checks what `git` made of the window.
let windowRequest (check: WindowCheck) : string =
    createObj
        [
            "action" ==> "checkWindow"
            "since" ==> check.Since
            "output" ==> check.Output
            "now" ==> check.Now
        ]
    |> Fable.Core.JS.JSON.stringify

/// The request that asks which files changed often enough to be worth analyzing. The scanned files of the
/// input are not sent.
let candidatesRequest (input: RankInput) : string =
    createObj
        [
            "action" ==> "candidates"
            "log" ==> input.Log
            "prefix" ==> input.Prefix
            "ignoredRevisions" ==> input.IgnoredRevisions
            "minCommits" ==> input.MinCommits
            "maxFilesPerCommit" ==> input.MaxFilesPerCommit
        ]
    |> Fable.Core.JS.JSON.stringify

/// The request that ranks scanned files by the history `git` gave.
let rankRequest (input: RankInput) : string =
    createObj
        [
            "action" ==> "rank"
            "since" ==> input.Since
            "log" ==> input.Log
            "prefix" ==> input.Prefix
            "ignoredRevisions" ==> input.IgnoredRevisions
            "minCommits" ==> input.MinCommits
            "maxFilesPerCommit" ==> input.MaxFilesPerCommit
            "files"
            ==> (input.Files
                 |> List.map (fun file ->
                     createObj
                         [
                             "filePath" ==> file.File
                             "violations" ==> (file.Findings |> List.map findingJson |> List.toArray)
                         ])
                 |> List.toArray)
        ]
    |> Fable.Core.JS.JSON.stringify
