// # TreeChangesTests
//
// This suite covers which changes on disk make a tree of the side bar read the workspace again. It needs no
// module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.TreeChangesTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Tree.Changes

/// Run the named file-change scenarios below.
let tests =
    testList (
        "Extension tree changes",
        [
            test (
                "writing a supported or configuring file starts a reading, unless every scan skips its directory",
                fun _ ->
                    let written =
                        [
                            "a.py"
                            "src/.esaconfig.json"
                            ".esaignore"
                            "notes.txt"
                            "obj/x.fs"
                            "a/dist/b.ts"
                        ]
                        |> List.filter changedByWriting

                    assertThat written (isEqualTo [ "a.py"; "src/.esaconfig.json"; ".esaignore" ])
            )
            test (
                "deleting a file or a folder starts a reading, unless every scan skips it",
                fun _ ->
                    let deleted =
                        [ "src"; "src/a.py"; "node_modules"; "bin/a.dll" ]
                        |> List.filter changedByDeleting

                    assertThat deleted (isEqualTo [ "src"; "src/a.py" ])
            )
        ]
    )
