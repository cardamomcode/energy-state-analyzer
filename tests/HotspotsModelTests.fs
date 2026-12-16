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

open Energy.Core.Paths
open Energy.Core.Report
open Energy.Core.Violation
open Energy.Extension.Hotspots.History
open Energy.Extension.Hotspots.Model
open Energy.Extension.Hotspots.Requests
open Energy.Extension.Tree.Rows
open Energy.Extension.WorkspaceAnalysis
open Energy.Extension.Hotspots.Exchange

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
        Skipped = []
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
let private labels state = rowsOf "/w" state |> List.map _.Label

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
                "git output past the limit says to shorten the window",
                fun _ ->
                    let tooLarge =
                        gitFailure
                            {
                                Code = "ERR_CHILD_PROCESS_STDIO_MAXBUFFER"
                                Said = ""
                            }

                    assertThat (tooLarge.Contains "shorter window") isTrue

                    assertThat (gitFailure { Code = "128"; Said = "fatal: bad" }) (isEqualTo "git failed: fatal: bad")

                    assertThat (gitFailure { Code = "ENOENT"; Said = "" }) (isEqualTo "git could not be run here.")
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
                    let rows = rowsOf "/w" (Ranked(report [ hotspot "src/billing/invoice.py" 31 27 ]))

                    assertThat
                        rows
                        (isEqualTo
                            [
                                {
                                    Label = "invoice.py"
                                    Description = "src/billing · 31 × 27 = 837"
                                    Tooltip =
                                        "Hotspot: 31 commits since 6.months × score 27 = 837\n310 lines changed. Top finding: nesting (high)."
                                    Target =
                                        File
                                            {
                                                InFolder = "/w"
                                                RelativePath = "src/billing/invoice.py"
                                            }
                                }
                            ])
            )
            test (
                "a file at the top of the tree has no directory to show",
                fun _ ->
                    let rows = rowsOf "/w" (Ranked(report [ hotspot "main.py" 1 5 ]))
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

                    assertThat (rowsOf "/w" Loading |> List.map _.Target) (isEqualTo [ Message ])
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
            test (
                "one workspace folder shows its rows directly, and several each hold theirs",
                fun _ ->
                    let one =
                        folderView { Name = "app"; Root = "/w/app" } (Ranked(report [ hotspot "a.py" 2 3 ]))

                    let two = folderView { Name = "lib"; Root = "/w/lib" } (Ranked(report []))

                    assertThat (topRows (Showing [ one ]) |> List.map _.Label) (isEqualTo [ "a.py" ])

                    let groups = topRows (Showing [ one; two ])
                    assertThat (groups |> List.map _.Label) (isEqualTo [ "app"; "lib" ])
                    assertThat (groups |> List.map _.Description) (isEqualTo [ "1 hotspot"; "0 hotspots" ])
                    assertThat (groups |> List.map _.Target) (isEqualTo [ Group "/w/app"; Group "/w/lib" ])
                    assertThat (rowsInGroup (Showing [ one; two ]) "/w/app" |> List.map _.Label) (isEqualTo [ "a.py" ])
                    assertThat (rowsInGroup NotStarted "/w/app") (isEqualTo [])
            )
            test (
                "before a reading the view says so, and with no folder it says to open one",
                fun _ ->
                    assertThat (topRows NotStarted |> List.map _.Label) (isEqualTo [ "Reading the history…" ])

                    assertThat
                        (topRows (Showing []) |> List.map _.Label)
                        (isEqualTo [ "Open a folder to see its hotspots." ])
            )
            test (
                "a file is beneath a folder by its path from it, and a name that starts with two dots still is",
                fun _ ->
                    let beneath file = pathFromFolder (Path "/w") (Path file)
                    assertThat (beneath "/w/a/b.py") (isEqualTo (Some "a/b.py"))
                    assertThat (beneath "/w/..hidden.py") (isEqualTo (Some "..hidden.py"))
                    assertThat (beneath "/w/a/../b.py") (isEqualTo (Some "b.py"))
            )
            test (
                "the folder itself, a path above it, and another tree are not beneath it",
                fun _ ->
                    let beneath file = pathFromFolder (Path "/w") (Path file)
                    assertThat (beneath "/w") (isEqualTo None)
                    assertThat (beneath "/x/b.py") (isEqualTo None)
                    assertThat (beneath "/b.py") (isEqualTo None)
                    assertThat (beneath "/w/../b.py") (isEqualTo None)
            )
            test (
                "a file's folder is the one that holds it, with its path from there",
                fun _ ->
                    let app = folderView { Name = "app"; Root = "/w/app" } Loading
                    let lib = folderView { Name = "lib"; Root = "/w/lib" } Loading

                    assertThat
                        (folderHolding [ app; lib ] (Path "/w/lib/src/a.py")
                         |> Option.map (fun (folder, path) -> folder.Folder.Name, path))
                        (isEqualTo (Some("lib", "src/a.py")))

                    assertThat
                        (folderHolding [ app; lib ] (Path "/elsewhere/a.py")
                         |> Option.map (fun (folder, _) -> folder.Folder.Name))
                        (isEqualTo None)
            )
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
