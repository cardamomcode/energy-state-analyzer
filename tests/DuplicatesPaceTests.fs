// # DuplicatesPaceTests
//
// This suite covers when the duplicates view compares again without being asked: which readings are too
// slow to repeat. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DuplicatesPaceTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Duplicates.Model
open Energy.Extension.Duplicates.Pace
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Tree.Rows

/// A folder in some state.
let private folderIn (name: string) (state: FolderState) : FolderDuplicates =
    {
        Folder = { Name = name; Root = "/" + name }
        State = state
    }

/// A folder whose modules took so many milliseconds to compare, under some cover.
let private comparedIn (name: string) (cover: Cover) (waited: float) : FolderDuplicates =
    folderIn
        name
        (Found
            {
                Comparison =
                    { nothingCompared defaultSettings with
                        Waited = waited
                    }
                Cover = cover
            })

/// Run the named pace scenarios below.
let tests =
    testList (
        "Extension duplicates pace",
        [
            test (
                "a reading is slow when the modules of all folders together held the editor for over a second",
                fun _ ->
                    let quick = [ comparedIn "app" everything 400.0; comparedIn "lib" everything 500.0 ]
                    let slow = [ comparedIn "app" everything 400.0; comparedIn "lib" everything 700.0 ]

                    assertThat (isSlow quick) (isEqualTo false)
                    assertThat (isSlow slow) (isEqualTo true)
            )
            test (
                "a folder that was not compared held the editor for no time",
                fun _ ->
                    let folders =
                        [
                            folderIn "app" Loading
                            folderIn "lib" (Unavailable "No files")
                            comparedIn "web" everything 900.0
                        ]

                    assertThat (isSlow folders) (isEqualTo false)
            )
        ]
    )
