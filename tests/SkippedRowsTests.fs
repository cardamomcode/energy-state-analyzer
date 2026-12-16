// # SkippedRowsTests
//
// This suite covers the row the hotspots view adds for files its scan could not analyze. It needs no module
// and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.SkippedRowsTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Scoping.Cover
open Energy.Extension.Hotspots.Model
open Energy.Extension.Hotspots.Requests
open Energy.Extension.WorkspaceAnalysis

/// The finding every hotspot here leads with.
let private nesting = { Type = "nesting"; Severity = "high" }

/// A hotspot with these numbers.
let private hotspot path commits score : Hotspot =
    {
        FilePath = path
        Commits = commits
        LinesChanged = commits * 10
        Score = score
        Weight = commits * score
        TopFinding = nesting
    }

/// A ranking of these hotspots that left no file out.
let private report hotspots : HotspotReport =
    {
        Since = "6.months"
        MinCommits = 2
        CommitsRead = 40
        CommitsSkipped = 3
        Hotspots = hotspots
        Skipped = []
        Cover = everything
    }

/// Run the named skipped-file scenarios below.
let tests =
    testList (
        "Extension skipped files",
        [
            test (
                "files the scan could not analyze are named in a row after the hotspots, with the reasons in its tooltip",
                fun _ ->
                    let skipped =
                        { report [ hotspot "a.py" 2 3 ] with
                            Skipped =
                                [
                                    {
                                        FileName = "b.py"
                                        Reason = "unreadable"
                                    }
                                    {
                                        FileName = "c.py"
                                        Reason = "bad config"
                                    }
                                ]
                        }

                    let rows = rowsOf "/w" (Ranked skipped)
                    assertThat (rows |> List.map _.Label) (isEqualTo [ "a.py"; "2 files could not be analyzed" ])

                    assertThat (rows |> List.last |> _.Tooltip) (isEqualTo "b.py: unreadable\nc.py: bad config")
            )
            test (
                "skipped files are named even when there are no hotspots, and a tooltip names at most ten",
                fun _ ->
                    let many =
                        [ 1..12 ]
                        |> List.map (fun number ->
                            {
                                FileName = $"f{number}.py"
                                Reason = "x"
                            })

                    let rows = rowsOf "/w" (Ranked { report [] with Skipped = many })
                    assertThat (rows |> List.length) (isEqualTo 2)
                    assertThat (rows |> List.last |> _.Label) (isEqualTo "12 files could not be analyzed")
                    assertThat (rows |> List.last |> _.Tooltip |> _.EndsWith("… and 2 more")) (isEqualTo true)
            )
        ]
    )
