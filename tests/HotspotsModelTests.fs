// # HotspotsModelTests
//
// This suite covers what the hotspots view shows and how the hotspots module is asked and read: the JSON
// requests, the responses, the rows, and the Explorer badges, and the reading of what `git rev-parse` says
// of a folder. It needs no module and no editor: responses are written out as text.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.HotspotsModelTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.HotspotsHistory
open Energy.Extension.HotspotsModel
open Energy.Extension.HotspotsRequests

let private nesting = { Type = "nesting"; Severity = "high" }

let private hotspot path commits score : Hotspot =
    {
        FilePath = path
        Commits = commits
        LinesChanged = commits * 10
        Score = score
        Weight = commits * score
        TopFinding = nesting
    }

let private report hotspots : HotspotReport =
    {
        Since = "6.months"
        MinCommits = 2
        CommitsRead = 40
        CommitsSkipped = 3
        Hotspots = hotspots
    }

/// A response of the module with the given hotspots, written as the module writes it.
let private responseOf (hotspots: string) =
    "{\"report\":{\"since\":\"6.months\",\"minCommits\":2,\"commitsScanned\":40,\"commitsSkipped\":3,"
    + "\"hotspotsFound\":1,\"hotspots\":["
    + hotspots
    + "]}}"

let private wireHotspot =
    """{"filePath":"src/a.py","commits":9,"linesChanged":120,"score":4,"hotspot":36,"topFinding":{"type":"nesting","severity":"high"}}"""

/// The labels of the rows of a state.
let private labels state = rowsOf state |> List.map _.Label

/// Run the named hotspots scenarios below.
let tests =
    testList (
        "Extension hotspots",
        [
            test (
                "the log arguments are asked for by action and window",
                fun _ ->
                    assertThat
                        (argumentsRequest "3.months")
                        (isEqualTo """{"action":"logArguments","since":"3.months"}""")
            )
            test (
                "the arguments for git are read from the module's answer, and its error is passed on",
                fun _ ->
                    assertThat
                        (argumentsFromResponse
                            """{"arguments":["log","--since=3.months"],"windowArguments":["rev-parse"]}""")
                        (isEqualTo (
                            Ok
                                {
                                    Window = [ "rev-parse" ]
                                    Log = [ "log"; "--since=3.months" ]
                                }
                        ))

                    assertThat
                        (argumentsFromResponse """{"error":"since must be a string"}""")
                        (isEqualTo (Error "since must be a string"))
            )
            test (
                "a window the module refuses is passed on with its reason",
                fun _ ->
                    let accepted = windowFromResponse """{"namesWindow":true}""" = Ok()

                    let refused =
                        windowFromResponse """{"error":"names no window"}""" = Error "names no window"

                    assertThat accepted isTrue
                    assertThat refused isTrue
            )
            test (
                "a bare git is never run on Windows",
                fun _ ->
                    let resolved = gitCommand true (Some "C:/git.exe") = Ok "C:/git.exe"
                    let bare = gitCommand false None = Ok "git"

                    assertThat resolved isTrue
                    assertThat (gitCommand true None) Result.isError
                    assertThat bare isTrue
            )
            test (
                "a ranking request carries the history, the limits, and each file's findings",
                fun _ ->
                    let request =
                        rankRequest
                            {
                                Since = "6.months"
                                Log = "log"
                                Prefix = "sub/"
                                IgnoredRevisions = ""
                                MinCommits = 2
                                MaxFilesPerCommit = 50
                                Files =
                                    [
                                        {
                                            File = "a.py"
                                            Findings = [ nesting ]
                                        }
                                    ]
                            }

                    assertThat
                        request
                        (isEqualTo
                            """{"action":"rank","since":"6.months","log":"log","prefix":"sub/","ignoredRevisions":"","minCommits":2,"maxFilesPerCommit":50,"files":[{"filePath":"a.py","violations":[{"type":"nesting","severity":"high"}]}]}""")
            )
            test (
                "a file's findings are told to the module by the names it knows them by",
                fun _ ->
                    let result: FileResult =
                        {
                            FilePath = "a.py"
                            Violations =
                                [
                                    {
                                        Line = 1
                                        Column = 0
                                        Type = PrimitiveObsession
                                        Severity = Medium
                                        Message = "m"
                                        Hotspots = []
                                    }
                                ]
                        }

                    assertThat
                        (scannedFileOf result)
                        (isEqualTo
                            {
                                File = "a.py"
                                Findings =
                                    [
                                        {
                                            Type = "primitive-obsession"
                                            Severity = "medium"
                                        }
                                    ]
                            })
            )
            test (
                "a ranking is read from the module's answer",
                fun _ ->
                    assertThat
                        (rankFromResponse (responseOf wireHotspot))
                        (isEqualTo (
                            Ok(report [ hotspot "src/a.py" 9 4 |> fun found -> { found with LinesChanged = 120 } ])
                        ))
            )
            test (
                "an error of the module, and a response that is not JSON, are failures with a message",
                fun _ ->
                    assertThat
                        (rankFromResponse """{"error":"files must be a list"}""")
                        (isEqualTo (Error "files must be a list"))

                    match rankFromResponse "{" with
                    | Error message ->
                        assertThat
                            (message.StartsWith "the hotspots module returned an unreadable response")
                            (isEqualTo true)
                    | Ok _ -> failwith "expected a failure"
            )
            test (
                "a hotspot is a row of its file name, its directory, and the numbers it is ranked by",
                fun _ ->
                    let rows = rowsOf (Ranked(report [ hotspot "src/billing/invoice.py" 31 27 ]))

                    assertThat
                        rows
                        (isEqualTo
                            [
                                {
                                    Label = "invoice.py"
                                    Description = "src/billing · 31 × 27 = 837"
                                    Tooltip =
                                        "Hotspot: 31 commits since 6.months × score 27 = 837\n310 lines changed. Top finding: nesting (high)."
                                    FilePath = Some "src/billing/invoice.py"
                                }
                            ])
            )
            test (
                "a file at the top of the tree has no directory to show",
                fun _ ->
                    let rows = rowsOf (Ranked(report [ hotspot "main.py" 1 5 ]))
                    assertThat (rows |> List.map _.Description) (isEqualTo [ "1 × 5 = 5" ])

                    assertThat
                        (rows
                         |> List.map _.Tooltip
                         |> List.head
                         |> _.StartsWith("Hotspot: 1 commit since"))
                        (isEqualTo true)
            )
            test (
                "the view says what is happening or why there is nothing, in rows with no file",
                fun _ ->
                    assertThat (labels Loading) (isEqualTo [ "Reading the history…" ])
                    assertThat (labels NotLoaded) (isEqualTo [ "Reading the history…" ])

                    assertThat
                        (labels (Unavailable "This folder is not in a git repository with a working tree."))
                        (isEqualTo [ "This folder is not in a git repository with a working tree." ])

                    assertThat
                        (labels (Ranked(report [])))
                        (isEqualTo
                            [
                                "No hotspots: no file with findings changed in at least 2 commits since 6.months."
                            ])

                    assertThat (rowsOf Loading |> List.map _.FilePath) (isEqualTo [ None ])
            )
            test (
                "a file at least half as heavy as the heaviest is hot, and the rest are warm",
                fun _ ->
                    let decorations =
                        decorationsOf (report [ hotspot "a.py" 10 10; hotspot "b.py" 5 10; hotspot "c.py" 1 10 ])

                    let heat path = decorations |> Map.find path |> _.Heat
                    assertThat (heat "a.py") (isEqualTo Hot)
                    assertThat (heat "b.py") (isEqualTo Hot)
                    assertThat (heat "c.py") (isEqualTo Warm)
            )
            test (
                "a hotspot has a badge and a tooltip in the Explorer, and other files have none",
                fun _ ->
                    let decorations = decorationsOf (report [ hotspot "src/a.py" 9 4 ])
                    assertThat (Map.containsKey "src/b.py" decorations) (isEqualTo false)
                    let found = Map.find "src/a.py" decorations
                    assertThat found.Badge (isEqualTo "🔥")
                    assertThat (found.Tooltip.StartsWith "Hotspot: 9 commits since 6.months") (isEqualTo true)
            )
            test ("no hotspots decorate nothing", fun _ -> assertThat (decorationsOf (report [])) (isEqualTo Map.empty))
            test (
                "git says a folder is in a repository: where, and under what path",
                fun _ ->
                    assertThat
                        (checkoutOf "true\nfalse\nsub/dir/\n/home/me/repo\n")
                        (isEqualTo (
                            Ok
                                {
                                    Prefix = "sub/dir/"
                                    Root = "/home/me/repo"
                                }
                        ))

                    assertThat
                        (checkoutOf "true\nfalse\n\n/home/me/repo\n")
                        (isEqualTo (Ok { Prefix = ""; Root = "/home/me/repo" }))
            )
            test (
                "a shallow clone and a folder outside a repository are refused with a reason",
                fun _ ->
                    match
                        checkoutOf "true\ntrue\n\n/home/me/repo\n", checkoutOf "false\nfalse\n\n\n", checkoutOf ""
                    with
                    | Error shallow, Error outside, Error nothing ->
                        assertThat (shallow.Contains "shallow clone") (isEqualTo true)
                        assertThat (outside.Contains "not in a git repository") (isEqualTo true)
                        assertThat nothing (isEqualTo outside)
                    | _ -> failwith "expected three refusals"
            )
        ]
    )
