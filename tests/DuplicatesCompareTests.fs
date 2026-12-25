// # DuplicatesCompareTests
//
// This suite compares a folder of real files through the packaged analysis modules, as the duplicates view
// does, and holds the result against what the command line reports for the same folder
// (parity/golden/duplicates-report-json). It needs the modules built into `modules/` (`npm run modules`),
// so it runs with the other module suites and CI runs it only where the modules are built.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DuplicatesCompareTests

open System
open System.Collections.Generic

open Fable.Core
open Fable.Core.JsInterop

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Duplicates.Compare
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Grammar

/// Node's temporary directory, for a folder of files to compare.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

[<Emit("JSON.parse($0)")>]
let private parse (text: string) : obj = nativeOnly

/// A context that loads modules from the repository's `modules/` directory.
let private context () : GrammarContext =
    {
        ExtensionPath = cwd ()
        LoadedLanguages = Dictionary()
        InFlightLoads = Dictionary()
    }

/// The corpus of copies the command line's reports are recorded over.
let private corpus () = resolvePath (Path "parity/duplicates")

/// What the command line reports for the corpus.
let private recorded () : obj =
    match
        Energy.Core.NodeInterop.readFileSyncSafe
            (Path "parity/golden/duplicates-report-json/duplicates.json")
            (Encoding "utf8")
    with
    | Ok text -> parse text
    | Error reason -> failwith reason

/// The copies of each group, as text that two reports can be compared by.
let private copiesOf (groups: DuplicateGroup list) : string list =
    groups
    |> List.map (fun group ->
        group.Copies
        |> List.map (fun copy -> $"%s{copy.FilePath}:%d{copy.StartLine}-%d{copy.EndLine}")
        |> String.concat " ")

/// The copies of each group of the recorded report.
let private recordedCopies (report: obj) : string list =
    unbox<obj array> report?groups
    |> Array.map (fun group ->
        unbox<obj array> group?copies
        |> Array.map (fun copy ->
            let path: string = copy?filePath
            let first: int = copy?startLine
            let last: int = copy?endLine
            $"%s{path}:%d{first}-%d{last}")
        |> String.concat " ")
    |> Array.toList

/// Compare every supported file beneath a folder.
let private compareFolder (root: Path) (settings: DuplicateSettings) =
    task {
        let (Path directory) = root

        match Energy.Core.Scan.resolveSupportedFiles [ directory ] directory with
        | Error reason -> return failwith reason
        | Ok files ->
            match! compareFiles (context ()) root settings files with
            | Ok comparison -> return comparison
            | Error reason -> return failwith (reason + " (run `npm run modules` first)")
    }

/// Run the named comparison scenarios below.
let tests =
    testList (
        "Extension duplicates comparison",
        [
            testAsync (
                "the modules of the languages together find what the command line finds",
                fun _ ->
                    toAsync (
                        task {
                            let report = recorded ()
                            let! comparison = compareFolder (corpus ()) defaultSettings

                            assertThat comparison.FilesCompared (isEqualTo (unbox<int> report?filesCompared))
                            assertThat comparison.GroupsFound (isEqualTo (unbox<int> report?groupsFound))
                            assertThat (copiesOf comparison.Groups) (isEqualTo (recordedCopies report))

                            assertThat
                                (comparison.Groups |> List.map _.RepeatedTokens)
                                (isEqualTo (
                                    unbox<obj array> report?groups
                                    |> Array.map (fun group -> unbox<int> group?repeatedTokens)
                                    |> Array.toList
                                ))

                            assertThat comparison.Skipped (isEqualTo [])
                        }
                    )
            )
            testAsync (
                "test files are compared when the settings include them",
                fun _ ->
                    toAsync (
                        task {
                            let! without = compareFolder (corpus ()) defaultSettings

                            let! including =
                                compareFolder
                                    (corpus ())
                                    { defaultSettings with
                                        IncludeTestFiles = true
                                    }

                            assertThat (including.FilesCompared - without.FilesCompared) (isEqualTo 1)
                        }
                    )
            )
            testAsync (
                "copies in a folder outside a project are found, with what they disagree on",
                fun _ ->
                    toAsync (
                        task {
                            let root =
                                resolvePath (Path(osTmpDir () + "/esa-duplicates-test-" + Guid.NewGuid().ToString("N")))

                            ensureDirectory root

                            let body name =
                                $"def %s{name}(rows, limit):\n    total = len(\"%s{name}\")\n    for row in rows:\n        if row > limit:\n            total = total + row * 2\n        else:\n            total = total - row\n    return total\n"

                            for name in [ "a"; "b"; "c" ] do
                                writeTextFile (joinPath root (Path $"%s{name}.py")) (body name)

                            let! comparison = compareFolder root defaultSettings

                            assertThat comparison.FilesCompared (isEqualTo 3)
                            // The time the module took is told with what it found.
                            assertThat (comparison.Waited > 0.0) (isEqualTo true)
                            assertThat (copiesOf comparison.Groups) (isEqualTo [ "a.py:2-8 b.py:2-8 c.py:2-8" ])

                            assertThat
                                (comparison.Groups |> List.map _.Differences)
                                (isEqualTo [ [ [ "\"a\""; "\"b\""; "\"c\"" ] ] ])
                        }
                    )
            )
        ]
    )
