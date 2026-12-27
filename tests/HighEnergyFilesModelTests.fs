// # HighEnergyFilesModelTests
//
// This suite covers what the high energy files view shows: the order of the files, what each row says, how many
// are listed, and the rows several workspace folders get. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.HighEnergyFilesModelTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.Tree.Rows
open Energy.Extension.WorkspaceAnalysis
open Energy.Extension.HighEnergyFiles.Model
open Energy.Extension.RuleFocus.Model
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Scope

/// One finding of a type and severity; the rest of it plays no part in the ranking.
let private finding (kind: ViolationType) (severity: Severity) : EnergyViolation =
    {
        Line = 1
        Column = 0
        Type = kind
        Severity = severity
        Message = ""
        Hotspots = []
    }

let private file path findings : FileResult =
    {
        FilePath = path
        Violations = findings
    }

/// A ranking of a folder that was taken whole.
let private ranking files skipped : Ranking =
    {
        Files = files
        Skipped = skipped
        Cover = everything
    }

/// The rows of one folder that holds these files.
let private rowsFor files =
    sectionsOf
        allRules
        [
            {
                Folder = { Name = "app"; Root = "/app" }
                State = Scanned(ranking files [])
            }
        ]
    |> topOf "no folder"

/// Run the named high-energy-files scenarios below.
let tests =
    testList (
        "Extension high energy files",
        [
            test (
                "files are listed by falling score, then by path, and clean files are left out",
                fun _ ->
                    let rows =
                        rowsFor
                            [
                                file "b.py" [ finding Nesting Medium ]
                                file "clean.py" []
                                file "src/a.py" [ finding Magic Low; finding Nesting High ]
                                file "a.py" [ finding Nesting Medium ]
                            ]

                    assertThat (rows |> List.map _.Label) (isEqualTo [ "a.py"; "a.py"; "b.py" ])

                    assertThat (rows |> List.map _.Description) (isEqualTo [ "src · score 10"; "score 4"; "score 4" ])
            )
            test (
                "a tooltip counts the findings and names the most serious",
                fun _ ->
                    let row =
                        rowsFor [ file "a.py" [ finding Magic Low; finding Nesting High ] ] |> List.head

                    assertThat
                        row.Tooltip
                        (isEqualTo "Score 10: 1 high, 0 medium, 1 low.\nTop finding: nesting (high).")
            )
            test (
                "only the highest-scoring files are listed, and a row says how many more there are",
                fun _ ->
                    let files =
                        [
                            for index in 1 .. listedFiles + 2 -> file $"f%d{index}.py" [ finding Magic Low ]
                        ]

                    let rows = rowsFor files
                    assertThat (List.length rows) (isEqualTo (listedFiles + 1))
                    assertThat (List.last rows).Label (isEqualTo "… and 2 more files with findings")
            )
            test (
                "a folder without findings says so",
                fun _ ->
                    assertThat
                        (rowsFor [ file "a.py" [] ] |> List.map _.Label)
                        (isEqualTo [ "No findings in any supported file." ])
            )
            test (
                "a folder with files that could not be analyzed does not claim there are no findings",
                fun _ ->
                    let skipped =
                        [
                            {
                                FileName = "b.py"
                                Reason = "unreadable"
                            }
                        ]

                    let labels files =
                        sectionsOf
                            allRules
                            [
                                {
                                    Folder = { Name = "app"; Root = "/app" }
                                    State = Scanned(ranking files skipped)
                                }
                            ]
                        |> topOf "no folder"
                        |> List.map _.Label

                    assertThat (labels []) (isEqualTo [ "No files were analyzed."; "1 file could not be analyzed" ])

                    assertThat
                        (labels [ file "a.py" [] ])
                        (isEqualTo
                            [
                                "No findings in the files that were analyzed."
                                "1 file could not be analyzed"
                            ])
            )
            test (
                "a ranking that left anything out says what, and not that no supported file has findings",
                fun _ ->
                    let labels ranked =
                        sectionsOf
                            allRules
                            [
                                {
                                    Folder = { Name = "app"; Root = "/app" }
                                    State = Scanned ranked
                                }
                            ]
                        |> topOf "no folder"
                        |> List.map _.Label

                    let analyzed = ranking [ file "a.py" [] ] []
                    let none = "No findings in the files that were analyzed."

                    assertThat
                        (labels
                            { analyzed with
                                Cover =
                                    { everything with
                                        Coverage = Scoped([ "svc" ], [ "svc: stopped at 1 files" ])
                                    }
                            })
                        (isEqualTo [ none; "svc: stopped at 1 files" ])

                    assertThat
                        (labels
                            { analyzed with
                                Cover =
                                    { everything with
                                        LeftOut = [ "b.py: generated" ]
                                    }
                            })
                        (isEqualTo [ none; "1 generated or very large file left out" ])

                    assertThat
                        (labels
                            { analyzed with
                                Cover =
                                    { everything with
                                        Unreadable = [ "secret" ]
                                    }
                            })
                        (isEqualTo [ none; "1 folder could not be read" ])
            )
            test (
                "the header names the scopes, and a folder with none says to open a file",
                fun _ ->
                    let scoped scopes =
                        Scanned
                            { ranking [] [] with
                                Cover =
                                    { everything with
                                        Coverage = Scoped(scopes, [])
                                    }
                            }

                    let cover scopes =
                        { everything with
                            Coverage = Scoped(scopes, [])
                        }

                    assertThat (scopeOf [ cover [ "a"; "b" ]; everything; cover [ "c" ] ]) (isEqualTo "a, b, c")

                    let labels =
                        sectionsOf
                            allRules
                            [
                                {
                                    Folder = { Name = "app"; Root = "/app" }
                                    State = scoped []
                                }
                            ]
                        |> topOf "no folder"
                        |> List.map _.Label

                    assertThat labels (isEqualTo [ "Open a file to rank the files of its package." ])
            )
            test (
                "under a rule focus the files are ranked by the rules in focus, and others are left out",
                fun _ ->
                    let sections =
                        sectionsOf
                            (focusOn [ Magic ])
                            [
                                {
                                    Folder = { Name = "app"; Root = "/app" }
                                    State =
                                        Scanned(
                                            ranking
                                                [
                                                    file "nested.py" [ finding Nesting High ]
                                                    file "both.py" [ finding Nesting High; finding Magic Low ]
                                                    file "magic.py" [ finding Magic Medium ]
                                                ]
                                                []
                                        )
                                }
                            ]

                    let rows = topOf "no folder" sections
                    assertThat (rows |> List.map _.Label) (isEqualTo [ "magic.py"; "both.py" ])
                    assertThat (rows |> List.map _.Description) (isEqualTo [ "score 4"; "score 1" ])

                    assertThat
                        (List.last rows).Tooltip
                        (isEqualTo "Score 1: 0 high, 0 medium, 1 low.\nTop finding: magic (low).")

                    assertThat (List.head sections).Summary (isEqualTo "2 files with findings")
            )
            test (
                "a folder with no finding of the rules in focus names them, and the header names them first",
                fun _ ->
                    let labels =
                        sectionsOf
                            (focusOn [ Magic ])
                            [
                                {
                                    Folder = { Name = "app"; Root = "/app" }
                                    State = Scanned(ranking [ file "nested.py" [ finding Nesting High ] ] [])
                                }
                            ]
                        |> topOf "no folder"
                        |> List.map _.Label

                    assertThat labels (isEqualTo [ "No findings of magic in any supported file." ])
                    assertThat (headerOf (focusOn [ Magic ]) "src/a") (isEqualTo "magic · src/a")
                    assertThat (headerOf (focusOn [ Magic ]) "") (isEqualTo "magic")
                    assertThat (headerOf allRules "src/a") (isEqualTo "src/a")
            )
        ]
    )
