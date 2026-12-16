// # ScopeTests
//
// This suite covers which files the High Energy Files view analyzes, over real directories, and which it
// leaves out as generated. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ScopeTests

open System

open Fable.Core

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Scoping.Generated
open Energy.Extension.Scoping.Scope

/// Node's temporary directory, for a folder of files to collect.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

/// A folder holding these files, by path from it.
let private folderWith (files: (string * string) list) : Path =
    let root =
        resolvePath (Path(osTmpDir () + "/esa-scope-test-" + Guid.NewGuid().ToString("N")))

    for path, text in files do
        let file = joinPath root (Path path)
        ensureDirectory (dirname file)
        writeTextFile file text

    root

/// A repository of two packages and some folders without one.
let private repository () =
    folderWith
        [
            "package.json", "{}"
            "tool.py", ""
            "services/billing/pyproject.toml", ""
            "services/billing/api.py", ""
            "services/billing/src/deep/round.py", ""
            "services/billing/plugins/tax/pyproject.toml", ""
            "services/billing/plugins/tax/rate.py", ""
            "scripts/run.py", ""
            "scripts/ci/check.py", ""
            "scripts/ci/old/dead.py", ""
            "web/package.json", "{}"
            "web/app.ts", ""
            "node_modules/lib/index.ts", ""
        ]

/// Limits under which the repository above counts as large.
let private large =
    { defaultLimits with
        SmallWorkspace = 2
    }

/// The collected files by path from the folder, and the coverage.
let private collectedFrom limits (root: Path) (openFiles: string list) =
    let collected =
        collect
            limits
            { Directory = root; Patterns = [] }
            (fun _ -> true)
            (openFiles |> List.map (fun path -> joinPath root (Path path)))

    let paths =
        collected.Files
        |> List.map (fun file -> (relativePath root file).Replace(pathSeparator, "/"))
        |> List.sort

    paths, collected.Coverage

/// Run the named scope scenarios below.
let tests =
    testList (
        "Extension scope",
        [
            test (
                "a small folder is taken whole, whatever is open, without what a scan skips",
                fun _ ->
                    let paths, coverage = collectedFrom defaultLimits (repository ()) []
                    let skipped = paths |> List.filter (fun path -> path.StartsWith "node_modules")
                    assertThat (List.length paths) (isEqualTo 8)
                    assertThat skipped (isEqualTo [])
                    assertThat (coverage = Whole) isTrue
            )
            test (
                "a large folder with nothing open has nothing in scope",
                fun _ ->
                    let paths, coverage = collectedFrom large (repository ()) []
                    assertThat paths (isEqualTo [])
                    assertThat (coverage = Scoped([], [])) isTrue
            )
            test (
                "an open file brings its package, deep files and all, but not a package below it",
                fun _ ->
                    let paths, coverage =
                        collectedFrom large (repository ()) [ "services/billing/api.py" ]

                    assertThat paths (isEqualTo [ "services/billing/api.py"; "services/billing/src/deep/round.py" ])

                    let expected =
                        Scoped([ "services/billing" ], [ "services/billing: 1 subfolder not scanned" ])

                    assertThat (coverage = expected) isTrue
            )
            test (
                "a package inside another is not counted as unscanned when it is in scope itself",
                fun _ ->
                    let _, coverage =
                        collectedFrom
                            large
                            (repository ())
                            [ "services/billing/api.py"; "services/billing/plugins/tax/rate.py" ]

                    let expected = Scoped([ "services/billing"; "services/billing/plugins/tax" ], [])
                    assertThat (coverage = expected) isTrue
            )
            test (
                "a folder that cannot be listed is reported",
                fun _ ->
                    let missing = joinPath (repository ()) (Path "gone")

                    let collected =
                        collect large { Directory = missing; Patterns = [] } (fun _ -> true) []

                    assertThat collected.Unreadable (isEqualTo [ "" ])
            )
            test (
                "a path above the folder or on another drive is outside it, a name starting with dots is not",
                fun _ ->
                    let inside =
                        [ ".."; "../a.py"; "D:/other/a.py"; "..data/a.py"; "src/a.py" ]
                        |> List.filter isInside

                    assertThat inside (isEqualTo [ "..data/a.py"; "src/a.py" ])
            )
            test (
                "only the files that are wanted count against the limit",
                fun _ ->
                    let root = repository ()

                    let collected =
                        collect
                            { large with FilesPerScope = 1 }
                            { Directory = root; Patterns = [] }
                            (fun path -> path = "services/billing/src/deep/round.py")
                            [ joinPath root (Path "services/billing/api.py") ]

                    assertThat (List.length collected.Files) (isEqualTo 1)
            )
            test (
                "a small folder with more directories than one scope lists is still taken whole",
                fun _ ->
                    let files = [ for index in 1..30 -> $"folder%d{index}/a.py", "" ]

                    let _, coverage =
                        collectedFrom { defaultLimits with Directories = 10 } (folderWith files) []

                    assertThat (coverage = Whole) isTrue
            )
            test (
                "outside a package an open file brings its folder and one level below",
                fun _ ->
                    let paths, _ = collectedFrom large (repository ()) [ "scripts/run.py" ]
                    assertThat paths (isEqualTo [ "scripts/ci/check.py"; "scripts/run.py" ])
            )
            test (
                "a file at the top brings one level below, without the packages, though the top has a marker",
                fun _ ->
                    let paths, _ = collectedFrom large (repository ()) [ "tool.py" ]
                    assertThat paths (isEqualTo [ "scripts/run.py"; "tool.py" ])
            )
            test (
                "files of two packages bring both, and an installed dependency brings none",
                fun _ ->
                    let _, coverage =
                        collectedFrom
                            large
                            (repository ())
                            [ "web/app.ts"; "scripts/ci/check.py"; "node_modules/lib/index.ts" ]

                    match coverage with
                    | Scoped(scopes, _) -> assertThat scopes (isEqualTo [ "web"; "scripts/ci" ])
                    | Whole -> failwith "expected scopes"
            )
            test (
                "a scope stops at its number of files, keeps the open one, and says so",
                fun _ ->
                    let paths, coverage =
                        collectedFrom
                            { large with FilesPerScope = 1 }
                            (repository ())
                            [ "services/billing/src/deep/round.py" ]

                    assertThat paths (isEqualTo [ "services/billing/src/deep/round.py" ])

                    let expected =
                        Scoped([ "services/billing" ], [ "services/billing: stopped at 1 files" ])

                    assertThat (coverage = expected) isTrue
            )
            test (
                "a generated mark at the top and a very large file are left out",
                fun _ ->
                    let root =
                        folderWith
                            [
                                "made.py", "# @generated\nx = 1\n"
                                "proto.py", "# Code generated by protoc. DO NOT EDIT.\n"
                                "big.py", String.replicate 600_000 "#"
                                "mine.py", "a = 1\n\n\n\n\n\n# DO NOT EDIT\n"
                            ]

                    let why name = whyLeftOut (joinPath root (Path name))
                    assertThat (why "made.py" = Some "generated") isTrue
                    assertThat (why "proto.py" = Some "generated") isTrue
                    assertThat (why "big.py" = Some "very large") isTrue
                    assertThat (why "mine.py" = None) isTrue
            )
            test (
                "git's answer names the files its attributes call generated",
                fun _ ->
                    let answer =
                        "a.py\000linguist-generated\000set\000b.py\000linguist-generated\000unspecified\000"

                    assertThat (markedByAttribute answer = Set.singleton "a.py") isTrue
            )
        ]
    )
