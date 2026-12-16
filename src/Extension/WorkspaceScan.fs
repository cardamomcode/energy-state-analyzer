// # WorkspaceScan
//
// Scans a workspace folder for the views of the side bar: the supported files asked for, each analyzed with the
// settings of its project, as the SARIF export does (SarifExport.fs). Unlike the export, a file that cannot be analyzed is
// left out and reported, and not a reason to show nothing: a ranking of what could be read beats none. A
// file is analyzed again only when it, or what governs it, has changed since the last scan.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.WorkspaceScan

open System.Collections.Generic
open System.Threading.Tasks

open Fable.Core

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.Report
open Energy.Extension.ConfigurationValues
open Energy.Extension.WorkspaceAnalysis

/// What a scan found: the files it analyzed, and those it left out.
type Scan =
    {
        Files: FileResult list
        Skipped: SkippedFile list
    }

/// A file's analysis, with what it was made from.
type private Cached = { Stamp: string; Result: FileResult }

/// The analyses of earlier scans, by workspace folder and then by file path. The scans that use it keep it
/// up to date.
type ScanCache =
    private
        {
            Folders: Dictionary<string, Dictionary<string, Cached>>
            /// Settles when the latest scan that uses the cache has ended.
            mutable Last: Task<unit>
        }

/// An empty cache.
let createCache () : ScanCache =
    {
        Folders = Dictionary()
        Last = Task.FromResult(())
    }

/// The analyses of one folder's earlier scans.
///
/// invariant: each folder has its own, so that forgetting the files a scan no longer finds does not forget
/// those of another folder.
let private entriesOf (cache: ScanCache) (Path folder) : Dictionary<string, Cached> =
    match cache.Folders.TryGetValue folder with
    | true, entries -> entries
    | false, _ ->
        let entries = Dictionary()
        cache.Folders[folder] <- entries
        entries

[<Emit("JSON.stringify($0)")>]
let private fingerprint (value: obj) : string = nativeOnly

[<Emit("`${$0.mtimeMs}:${$0.size}`")>]
let private stampOfStat (stat: obj) : string = nativeOnly

/// What a file's analysis is made from: the settings that govern it, and when and how large the file is.
///
/// decision: modification time and size stand for the content. A change that keeps both is not noticed, which
/// the next refresh after the file is saved again repairs; hashing every file on every scan would read the
/// whole workspace to avoid reading part of it.
let private stampOf (settings: AnalysisSettings) (file: Path) : string option =
    try
        Some(fingerprint settings + "|" + stampOfStat (statSync file))
    with _ ->
        None

let private skip (file: Path) (error: AnalysisError) : SkippedFile =
    let (Path name) = file

    {
        FileName = name
        Reason = analysisErrorMessage error
    }

/// Analyze one file, or take its earlier analysis when nothing it is made from has changed.
let private analyzeCached (entries: Dictionary<string, Cached>) workspaceDir grammar (export: ExportFile) =
    task {
        let file = export.File.File
        let (Path key) = file
        let stamp = stampOf export.Settings file

        match entries.TryGetValue key, stamp with
        | (true, cached), Some current when cached.Stamp = current -> return Ok cached.Result
        | _ ->
            let! analysis = analyzeFile workspaceDir grammar export

            match analysis, stamp with
            | Ok result, Some current -> entries[key] <- { Stamp = current; Result = result }
            | _ -> entries.Remove key |> ignore

            return analysis |> Result.mapError (skip file)
    }

/// The files of the projects whose settings could be read, with those settings, and the files of the others,
/// which are skipped.
let private withSettings settingsFor (files: Energy.Core.Scan.ProjectFile list) =
    let projects =
        files
        |> List.groupBy _.Project
        |> List.map (fun (_, projectFiles) -> projectFiles, settingsFor (List.head projectFiles).File)

    let exports =
        projects
        |> List.collect (fun (projectFiles, settings) ->
            match settings with
            | Ok known -> projectFiles |> List.map (fun file -> { File = file; Settings = known })
            | Error _ -> [])

    let unreadable =
        projects
        |> List.collect (fun (projectFiles, settings) ->
            match settings with
            | Ok _ -> []
            | Error error -> projectFiles |> List.map (fun file -> skip file.File error))

    exports |> List.sortBy (fun export -> export.File.File), unreadable

/// Forget the analyses of files that are no longer there, so that they do not add up.
let private prune (entries: Dictionary<string, Cached>) =
    entries.Keys
    |> Seq.filter (Path >> existsSync >> not)
    |> Seq.toList
    |> List.iter (entries.Remove >> ignore)

/// Run a scan when the scans before it that share the cache have ended.
let private inTurn (cache: ScanCache) (scan: unit -> Task<'a>) : Task<'a> =
    let previous = cache.Last
    let turn = TaskCompletionSource<unit>()
    cache.Last <- turn.Task

    task {
        do! previous

        try
            return! scan ()
        finally
            turn.SetResult(())
    }

/// Analyze these files of a folder, each with the settings of its project.
let private analyzeAll entries workspaceDir grammar settingsFor files : Task<Scan> =
    task {
        let exports, unreadable = withSettings settingsFor files
        let analyzed = ResizeArray<FileResult>()
        let skipped = ResizeArray<SkippedFile>(unreadable: SkippedFile list)

        for export in exports do
            do! yieldToHost ()

            match! analyzeCached entries workspaceDir grammar export with
            | Ok result -> analyzed.Add result
            | Error left -> skipped.Add left

        return
            {
                Files = List.ofSeq analyzed
                Skipped = List.ofSeq skipped
            }
    }

/// Scan the listed files of a workspace folder. `settingsFor` reads the analysis settings that govern one file.
/// Files a nested project's `.esaignore` excludes are left out.
///
/// invariant: a file that cannot be analyzed, or whose project's settings cannot be read, is reported in
/// `Skipped`, and the others are still analyzed.
/// invariant: the editor is given the chance to run between files, so many files do not hold it.
/// invariant: the scans that share a cache take turns, so two of them never analyze the same file at once.
let scanFiles
    (cache: ScanCache)
    (workspaceDir: Path)
    grammar
    settingsFor
    (files: Path list)
    : Task<Result<Scan, AnalysisError>> =
    inTurn cache (fun () ->
        task {
            match Energy.Core.Scan.withProjects workspaceDir files with
            | Error reason -> return Error(ConfigurationFailed reason)
            | Ok located ->
                let entries = entriesOf cache workspaceDir
                prune entries
                let! scan = analyzeAll entries workspaceDir grammar settingsFor located
                return Ok scan
        })
