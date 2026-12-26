// # WorkspaceScanTests
//
// This suite scans a workspace folder of real files through the packaged analysis modules, as the hotspots
// view does. It needs the modules built into `modules/` (`npm run modules`), so it runs with the other
// module suites and CI runs it only where the modules are built.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.WorkspaceScanTests

open System
open System.Collections.Generic

open Fable.Core

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.ConfigurationValues
open Energy.Extension.Grammar
open Energy.Extension.WorkspaceScan

/// Node's temporary directory, for a workspace of files to scan.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

/// A context that loads modules from the repository's `modules/` directory.
let private context () : GrammarContext =
    {
        ExtensionPath = cwd ()
        LoadedLanguages = Dictionary()
        InFlightLoads = Dictionary()
    }

/// Settings with no project file and no check switched off.
let private defaultSettings: AnalysisSettings =
    {
        Config = null
        Switches =
            {
                Disabled = []
                Enabled = []
                IncludeTestFiles = false
            }
    }

/// A workspace folder with a clean file, and a project of its own, with a file, whose settings cannot be read.
let private workspaceFolder () =
    let root =
        resolvePath (Path(osTmpDir () + "/esa-scan-test-" + Guid.NewGuid().ToString("N")))

    ensureDirectory (joinPath root (Path "broken"))
    writeTextFile (joinPath root (Path "a.py")) "x = 1\n"
    writeTextFile (joinPath root (Path "broken/.esaconfig.json")) "{}"
    writeTextFile (joinPath root (Path "broken/b.py")) "y = 2\n"
    root

/// Settings for every file but those of the `broken` project, whose settings cannot be read.
let private settingsExceptBroken (Path file) =
    if file.Contains "/broken/" then
        Error(ConfigurationFailed "bad config")
    else
        Ok defaultSettings

/// Ask for every file.
let private everyFile (_: string) = true

/// Scan those of the folder's files that are wanted, by path from the folder.
let private scanWorkspace cache root grammar settingsFor (wanted: string -> bool) =
    [ "a.py"; "broken/b.py" ]
    |> List.filter wanted
    |> List.map (fun path -> joinPath root (Path path))
    |> scanFiles cache root grammar settingsFor

/// The findings of each scanned file, by its path from the folder.
let private findingsOf scanned =
    match scanned with
    | Ok scan -> scan.Files |> List.map (fun file -> file.FilePath, List.length file.Violations)
    | Error error -> failwith (analysisErrorMessage error + " (run `npm run modules` first)")

/// Run the named workspace-scan scenarios below.
let tests =
    testList (
        "Extension workspace scan",
        [
            testAsync (
                "a scan leaves out the files it cannot analyze and keeps the others, and says which",
                fun _ ->
                    toAsync (
                        task {
                            let! scanned =
                                scanWorkspace
                                    (createCache ())
                                    (workspaceFolder ())
                                    (context ())
                                    settingsExceptBroken
                                    everyFile

                            assertThat (findingsOf scanned) (isEqualTo [ "a.py", 0 ])

                            match scanned with
                            | Error error -> failwith (analysisErrorMessage error)
                            | Ok scan ->
                                assertThat (scan.Skipped |> List.length) (isEqualTo 1)
                                let left = List.head scan.Skipped
                                assertThat (left.FileName.EndsWith "broken/b.py") (isEqualTo true)
                                assertThat (left.Reason.Contains "bad config") (isEqualTo true)
                        }
                    )
            )
            testAsync (
                "a file that changed since the last scan is analyzed again, and one that did not is not",
                fun _ ->
                    toAsync (
                        task {
                            let root = workspaceFolder ()
                            let cache = createCache ()
                            let grammar = context ()

                            let! first = scanWorkspace cache root grammar settingsExceptBroken everyFile
                            assertThat (findingsOf first) (isEqualTo [ "a.py", 0 ])

                            writeTextFile
                                (joinPath root (Path "a.py"))
                                "def f(a):\n    if a == 42:\n        return 42\n    return 0\n"

                            let! second = scanWorkspace cache root grammar settingsExceptBroken everyFile
                            assertThat (findingsOf second |> List.map fst) (isEqualTo [ "a.py" ])
                            assertThat (findingsOf second |> List.map snd |> List.head > 0) (isEqualTo true)

                            let! third = scanWorkspace cache root grammar settingsExceptBroken everyFile
                            assertThat (findingsOf third) (isEqualTo (findingsOf second))
                        }
                    )
            )
            testAsync (
                "a file that is not asked for is neither analyzed nor reported as left out",
                fun _ ->
                    toAsync (
                        task {
                            let! scanned =
                                scanWorkspace
                                    (createCache ())
                                    (workspaceFolder ())
                                    (context ())
                                    settingsExceptBroken
                                    ((=) "a.py")

                            match scanned with
                            | Error error -> failwith (analysisErrorMessage error)
                            | Ok scan ->
                                assertThat (scan.Files |> List.map _.FilePath) (isEqualTo [ "a.py" ])
                                assertThat (List.isEmpty scan.Skipped) isTrue
                        }
                    )
            )
            testAsync (
                "a file that is not asked for keeps its analysis for when it is again",
                fun _ ->
                    toAsync (
                        task {
                            let root = workspaceFolder ()
                            let cache = createCache ()
                            let grammar = context ()

                            let! first = scanWorkspace cache root grammar settingsExceptBroken everyFile
                            let! _ = scanWorkspace cache root grammar settingsExceptBroken (fun _ -> false)
                            let! again = scanWorkspace cache root grammar settingsExceptBroken everyFile

                            match first, again with
                            | Ok before, Ok after ->
                                let kept = obj.ReferenceEquals(List.head before.Files, List.head after.Files)
                                assertThat kept isTrue
                            | _ -> failwith "expected both scans to succeed"
                        }
                    )
            )
            testAsync (
                "a scan of one folder keeps the analyses of another",
                fun _ ->
                    toAsync (
                        task {
                            let one = workspaceFolder ()
                            let other = workspaceFolder ()
                            let cache = createCache ()
                            let grammar = context ()

                            let! first = scanWorkspace cache one grammar settingsExceptBroken everyFile
                            let! _ = scanWorkspace cache other grammar settingsExceptBroken everyFile
                            let! again = scanWorkspace cache one grammar settingsExceptBroken everyFile

                            // A cached analysis is the same object, and a new one is not.
                            match first, again with
                            | Ok before, Ok after ->
                                let kept = obj.ReferenceEquals(List.head before.Files, List.head after.Files)
                                assertThat kept isTrue
                            | _ -> failwith "expected both scans to succeed"
                        }
                    )
            )
        ]
    )
