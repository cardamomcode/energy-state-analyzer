// # DuplicatesPaceTests
//
// This suite covers when the duplicates view compares again without being asked: which readings are too
// slow to repeat, when other open files change the list, and what a change does while a reading
// runs. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DuplicatesPaceTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Duplicates.Model
open Energy.Extension.Duplicates.Pace
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Scope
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

                    assertThat (paceOf quick) (isEqualTo Quick)
                    assertThat (paceOf slow) (isEqualTo Slow)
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

                    assertThat (paceOf folders) (isEqualTo Quick)
            )
            test (
                "other open files change nothing where every folder was compared whole",
                fun _ ->
                    let scoped =
                        { everything with
                            Coverage = Scoped([ "svc" ], [])
                        }

                    let whole = [ comparedIn "app" everything 10.0; comparedIn "lib" everything 10.0 ]
                    let one = [ comparedIn "app" everything 10.0; comparedIn "lib" scoped 10.0 ]

                    assertThat (scopeDecides whole) (isEqualTo false)
                    assertThat (scopeDecides one) (isEqualTo true)
            )
            test (
                "a folder that is not compared yet may be compared by the open files",
                fun _ ->
                    assertThat (scopeDecides [ folderIn "app" Loading ]) (isEqualTo true)
                    assertThat (scopeDecides [ folderIn "app" (Unavailable "No files") ]) (isEqualTo true)
            )
            test (
                "a change that comes by itself repeats a quick reading and only notes a slow one",
                fun _ ->
                    assertThat (reactionTo (Ended Quick)) (isEqualTo CompareAgain)
                    assertThat (reactionTo (Ended Slow)) (isEqualTo SayOutOfDate)
            )
            test (
                "a change that comes while a reading runs is decided when the reading has ended",
                fun _ -> assertThat (reactionTo Running) (isEqualTo DecideAfterReading)
            )
        ]
    )
