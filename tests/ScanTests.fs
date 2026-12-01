// # ScanTests
//
// This suite exercises how scan inputs resolve to supported files: a glob with a compound suffix matches
// that suffix exactly, and a directory scan skips generated and dependency directories. Tests are
// registered by Main.fs and read the fixture tree under `tests/scan-fixtures/`.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ScanTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.Scan

/// Resolve scan inputs against the fixture tree and check which files are selected.
let tests =
    testList (
        "Scan input resolution",
        [
            test (
                "keeps compound glob suffixes exact",
                fun _ ->
                    let resolved = resolveSupportedFiles [ "tests/scan-fixtures/**/*.hpp.in" ] (cwd ())

                    let (Path file) = List.head resolved

                    assertThat resolved.Length (isEqualTo 1)
                    assertThat (file.EndsWith("widget.hpp.in", System.StringComparison.Ordinal)) isTrue
            )
            test (
                "skips generated and dependency directories when recursively scanning",
                fun _ ->
                    let resolved =
                        resolveSupportedFiles [ "tests/scan-fixtures/ignored-directories" ] (cwd ())

                    let paths = resolved |> List.map (fun (Path path) -> path)

                    assertThat paths.Length (isEqualTo 1)
                    assertThat ((List.head paths).EndsWith("source.py", System.StringComparison.Ordinal)) isTrue
            )
        ]
    )
