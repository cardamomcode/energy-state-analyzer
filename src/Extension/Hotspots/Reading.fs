// # Reading
//
// Reads the hotspots of a workspace folder: asks the hotspots module which `git` commands to run, runs them
// (Hotspots/History.fs), analyzes the files that changed often enough to be hotspots (WorkspaceScan.fs, which
// is tolerant of files it cannot analyze), and has the module rank them. Each step that fails ends the reading with its reason, in words for the reader.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.Reading

open System.Threading.Tasks

open Fable.Core

open Energy.Core.AnalysisError
open Energy.Core.Paths
open Energy.Extension.Grammar
open Energy.Extension.Hotspots.Model
open Energy.Extension.Hotspots.Requests
open Energy.Extension.Hotspots.Exchange
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views
open Energy.Extension.WorkspaceScan

/// Continue with the next step when this one succeeded, and keep its failure when it did not.
let private thenAsync (next: 'a -> Task<Result<'b, string>>) (result: Task<Result<'a, string>>) =
    task {
        match! result with
        | Error reason -> return Error reason
        | Ok value -> return! next value
    }

/// Put an analysis failure in words for the reader.
let private failureText = analysisErrorMessage

/// Load the hotspots module.
let private loadHotspotsModule grammar =
    task {
        let! loaded = getOrLoadHotspots grammar
        return loaded |> Result.mapError failureText
    }

/// The time in whole seconds since the Unix epoch, which the module cannot read for itself.
[<Emit("Math.floor(Date.now() / 1000)")>]
let private nowSeconds () : float = nativeOnly

/// Read the history of the workspace folder, refusing a window that `git` could not read.
let private readHistory loaded (settings: HotspotSettings) (root: string) (arguments: GitArguments) =
    let checkWindow output =
        askWindow
            loaded
            {
                Since = settings.Since
                Output = output
                Now = nowSeconds ()
            }

    task {
        let! git = resolvedGitPath ()
        return! History.read git root arguments checkWindow
    }

/// Scan the wanted files of the workspace folder with the settings of each file's project.
let private scanFolder cache grammar (root: string) wanted : Task<Result<Scan, string>> =
    task {
        let settingsFor (Path file) =
            uriFromFilePath file |> Energy.Extension.Configuration.readAnalysisSettingsFor

        let! scanned = scanWorkspace cache (Path root) grammar settingsFor wanted
        return scanned |> Result.mapError failureText
    }

/// What the module is told of a history; the scanned files are added once they are known.
let private historyInput (settings: HotspotSettings) (history: History.History) : RankInput =
    {
        Since = settings.Since
        Log = history.Log
        Prefix = history.Prefix
        IgnoredRevisions = history.IgnoredRevisions
        MinCommits = settings.MinCommits
        MaxFilesPerCommit = settings.MaxFilesPerCommit
        Files = []
    }

/// Have the module rank the scanned files by the history.
let private rank loaded (input: RankInput) (scan: Scan) : Result<HotspotReport, string> =
    askRanking
        loaded
        { input with
            Files = scan.Files |> List.map scannedFileOf
        }
    |> Result.map (fun report -> { report with Skipped = scan.Skipped })

/// Analyze the files that changed often enough to be hotspots, and rank them.
let private rankCandidates cache grammar (root: string) loaded (input: RankInput) =
    askCandidates loaded input
    |> Task.FromResult
    |> thenAsync (fun candidates ->
        scanFolder cache grammar root candidates.Contains
        |> thenAsync (fun scan -> rank loaded input scan |> Task.FromResult))

/// The hotspots of a workspace folder. The cache holds the analyses of the scans before it.
let readHotspots cache grammar (root: string) (settings: HotspotSettings) : Task<Result<HotspotReport, string>> =
    loadHotspotsModule grammar
    |> thenAsync (fun loaded ->
        askArguments loaded settings.Since
        |> Task.FromResult
        |> thenAsync (readHistory loaded settings root)
        |> thenAsync (fun history -> historyInput settings history |> rankCandidates cache grammar root loaded))
