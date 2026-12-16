// # HotspotsScopeTests
//
// This suite covers what the hotspots view says when it ranks the scope of the open files and not a whole
// folder.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.HotspotsScopeTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Hotspots.Model
open Energy.Extension.Hotspots.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Scope

/// The labels of the rows of a ranking of these scopes that found no hotspot.
let private labels scopes notes =
    let report: HotspotReport =
        {
            Since = "6.months"
            MinCommits = 2
            CommitsRead = 40
            CommitsSkipped = 3
            Hotspots = []
            Skipped = []
            Cover =
                { everything with
                    Coverage = Scoped(scopes, notes)
                }
        }

    rowsOf "/w" (Ranked report) |> List.map _.Label

/// Run the named scenarios below.
let tests =
    testList (
        "Extension hotspots scope",
        [
            test (
                "with nothing in scope the view asks for a file to be opened",
                fun _ -> assertThat (labels [] []) (isEqualTo [ "Open a file to rank the hotspots of its package." ])
            )
            test (
                "a ranking of a scope does not speak for the folder, and says what it left out",
                fun _ ->
                    assertThat
                        (labels [ "svc" ] [ "svc: stopped at 1 files" ])
                        (isEqualTo
                            [
                                "No hotspots: no file that was analyzed and has findings changed in at least 2 commits since 6.months."
                                "svc: stopped at 1 files"
                            ])
            )
        ]
    )
