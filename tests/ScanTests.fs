// # ScanTests
//
// This suite exercises how scan inputs resolve to supported files: a glob with a compound suffix matches
// that suffix exactly, and a directory scan skips generated and dependency directories. Tests are
// registered by Main.fs and read the fixture tree under `tests/scan-fixtures/`.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ScanTests

open Fable.Core
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.Scan

/// Read the operating system's temporary directory for the project fixtures below.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

/// A unique temporary workspace with a package `packages/app` that has its own configuration, a source
/// file in it, and a source file outside it.
let private workspaceWithPackage () =
    let root =
        resolvePath (Path(osTmpDir () + "/esa-scan-project-test-" + System.Guid.NewGuid().ToString("N")))

    let app = joinPath root (Path "packages/app")
    ensureDirectory (joinPath app (Path "generated"))
    writeTextFile (joinPath app (Path ".esaconfig.json")) "{}"
    writeTextFile (joinPath app (Path "main.py")) "x = 1\n"
    writeTextFile (joinPath app (Path "generated/api.py")) "x = 1\n"
    writeTextFile (joinPath root (Path "tool.py")) "x = 1\n"
    root, app

/// The files of a scan of `root`, each with its project, or the reason the scan was refused.
let private scanned (Path rootDir as root) =
    resolveSupportedFiles [ rootDir ] rootDir |> Result.bind (withProjects root)

/// The files of a scan that is expected to succeed.
let private resolved root = scanned root |> Result.defaultValue []

/// Pin how a workspace export pairs scanned files with their projects.
let private projectTests =
    [
        test (
            "an .esaignore with a line the matcher does not read refuses the scan, at either level",
            fun _ ->
                let (Path rootDir as root), (Path appDir as app) = workspaceWithPackage ()
                writeTextFile (joinPath app (Path ".esaignore")) "!generated\n"

                assertThat
                    (scanned root)
                    (isEqualTo (
                        Error(
                            "Invalid "
                            + appDir
                            + "/.esaignore: line 1: a pattern cannot be negated with !: !generated"
                        )
                    ))

                writeTextFile (joinPath app (Path ".esaignore")) "generated\n"
                writeTextFile (joinPath root (Path ".esaignore")) "src/*.py\n"

                assertThat
                    (scanned root)
                    (isEqualTo (
                        Error(
                            "Invalid "
                            + rootDir
                            + "/.esaignore: line 1: a pattern with * names one file or directory and holds no /: src/*.py"
                        )
                    ))
        )
        test (
            "pairs each scanned file with its nearest project",
            fun _ ->
                let (Path rootDir as root), app = workspaceWithPackage ()

                let files = resolved root

                assertThat
                    (files |> List.map (fun file -> relativePath root file.File, file.Project))
                    (isEqualTo
                        [
                            "packages/app/generated/api.py", app
                            "packages/app/main.py", app
                            "tool.py", root
                        ])
        )
        test (
            "a nested project's .esaignore excludes its files, relative to that project",
            fun _ ->
                let (Path rootDir as root), app = workspaceWithPackage ()
                writeTextFile (joinPath app (Path ".esaignore")) "generated/\n"

                let files = resolved root

                assertThat
                    (files |> List.map (fun file -> relativePath root file.File))
                    (isEqualTo [ "packages/app/main.py"; "tool.py" ])
        )
        test (
            "the workspace folder's .esaignore still excludes files of a nested project",
            fun _ ->
                let (Path rootDir as root), _ = workspaceWithPackage ()
                writeTextFile (joinPath root (Path ".esaignore")) "packages/app/generated/\n"

                let files = resolved root

                assertThat
                    (files |> List.map (fun file -> relativePath root file.File))
                    (isEqualTo [ "packages/app/main.py"; "tool.py" ])
        )
    ]

/// Resolve scan inputs against the fixture tree and check which files are selected.
let tests =
    testList (
        "Scan input resolution",
        [
            test (
                "keeps compound glob suffixes exact",
                fun _ ->
                    let resolved =
                        resolveSupportedFiles [ "tests/scan-fixtures/**/*.hpp.in" ] (cwd ())
                        |> Result.defaultValue []

                    let (Path file) = List.head resolved

                    assertThat resolved.Length (isEqualTo 1)
                    assertThat (file.EndsWith("widget.hpp.in", System.StringComparison.Ordinal)) isTrue
            )
            test (
                "skips generated and dependency directories when recursively scanning",
                fun _ ->
                    let resolved =
                        resolveSupportedFiles [ "tests/scan-fixtures/ignored-directories" ] (cwd ())
                        |> Result.defaultValue []

                    let paths = resolved |> List.map (fun (Path path) -> path)

                    assertThat paths.Length (isEqualTo 1)
                    assertThat ((List.head paths).EndsWith("source.py", System.StringComparison.Ordinal)) isTrue
            )
        ]
        @ projectTests
    )
