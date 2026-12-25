// # DuplicatesModelTests
//
// This suite covers what the duplicates view shows: the row of a group and the rows of its copies, what
// stands in place of the groups when there are none, the rows several workspace folders get, how a module's
// answer is read, and how the answers of several modules are put together. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DuplicatesModelTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Duplicates.Exchange
open Energy.Extension.Duplicates.Model
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Scope
open Energy.Extension.Tree.Rows

let private copy path first last : Copy =
    {
        FilePath = path
        StartLine = first
        EndLine = last
    }

/// A group of copies of so many tokens each.
let private group tokens copies differences : DuplicateGroup =
    {
        Tokens = tokens
        RepeatedTokens = tokens * (List.length copies - 1)
        Copies = copies
        Differences = differences
    }

let private comparison groups : Comparison =
    { nothingCompared defaultSettings with
        FilesCompared = 3
        GroupsFound = List.length groups
        Groups = groups
    }

let private app = { Name = "app"; Root = "/app" }

/// One folder that was compared whole.
let private folderOf (found: Comparison) : FolderDuplicates list =
    [
        {
            Folder = app
            State =
                Found
                    {
                        Comparison = found
                        Cover = everything
                    }
        }
    ]

let private orders =
    group
        45
        [
            copy "src/orders.py" 3 9
            copy "src/invoices.py" 12 18
            copy "refunds.py" 20 20
        ]
        [ [ "orders"; "invoices"; "refunds" ]; [ "tax"; "tax"; "fee" ] ]

/// Run the named duplicates scenarios below.
let tests =
    testList (
        "Extension duplicates",
        [
            test (
                "a group is named by the files of its copies and says how much it repeats",
                fun _ ->
                    let row = rowsAt (folderOf (comparison [ orders ])) None |> List.exactlyOne

                    assertThat row.Label (isEqualTo "orders.py, invoices.py, refunds.py")
                    assertThat row.Description (isEqualTo "3 × 45 tokens")
                    assertThat row.Target (isEqualTo (Folded "/app\n0"))

                    assertThat
                        row.Tooltip
                        (isEqualTo (
                            String.concat
                                "\n"
                                [
                                    "45 tokens in 3 places: 90 repeated."
                                    "src/orders.py, lines 3–9"
                                    "src/invoices.py, lines 12–18"
                                    "refunds.py, line 20"
                                    "The copies differ in:"
                                    "orders / invoices / refunds"
                                    "tax / fee"
                                ]
                        ))
            )
            test (
                "copies in one file name it once, and more files than a row names are counted",
                fun _ ->
                    let inOne = group 30 [ copy "a.py" 1 4; copy "a.py" 9 12; copy "a.py" 20 23 ] []

                    let inMany =
                        group 30 [ for name in [ "a"; "b"; "c"; "d"; "e" ] -> copy $"%s{name}.py" 1 4 ] []

                    let rows = rowsAt (folderOf (comparison [ inOne; inMany ])) None

                    assertThat (rows |> List.map _.Label) (isEqualTo [ "a.py"; "a.py, b.py, c.py + 2 more" ])
                    assertThat ((List.head rows).Tooltip.EndsWith "The copies are the same text.") (isEqualTo true)
            )
            test (
                "opening a group shows its copies, each of which shows its lines",
                fun _ ->
                    let folders = folderOf (comparison [ group 30 [ copy "x.py" 1 2 ] []; orders ])
                    let rows = rowsAt folders (Some "/app\n1")

                    assertThat (rows |> List.map _.Label) (isEqualTo [ "orders.py"; "invoices.py"; "refunds.py" ])

                    assertThat
                        (rows |> List.map _.Description)
                        (isEqualTo [ "src · lines 3–9"; "src · lines 12–18"; "line 20" ])

                    assertThat
                        (List.head rows).Target
                        (isEqualTo (
                            Lines(
                                {
                                    InFolder = "/app"
                                    RelativePath = "src/orders.py"
                                },
                                { First = 3; Last = 9 }
                            )
                        ))

                    assertThat (rowsAt folders (Some "/app\n7")) (isEqualTo [])
            )
            test (
                "a row says how many groups are not listed",
                fun _ ->
                    let found =
                        { comparison [ orders ] with
                            GroupsFound = 4
                        }

                    assertThat
                        (rowsAt (folderOf found) None |> List.map _.Label)
                        (isEqualTo [ "orders.py, invoices.py, refunds.py"; "… and 3 more groups" ])
            )
            test (
                "a folder without duplicates says so only when every file was compared",
                fun _ ->
                    let labels found cover =
                        rowsAt
                            [
                                {
                                    Folder = app
                                    State = Found { Comparison = found; Cover = cover }
                                }
                            ]
                            None
                        |> List.map _.Label

                    let skipped =
                        { comparison [] with
                            Skipped =
                                [
                                    {
                                        FileName = "b.py"
                                        Reason = "unreadable"
                                    }
                                ]
                        }

                    assertThat
                        (labels (comparison []) everything)
                        (isEqualTo [ "No code is written in 3 places or more." ])

                    assertThat
                        (labels skipped everything)
                        (isEqualTo
                            [
                                "No code in the files that were compared is written in 3 places or more."
                                "1 file could not be analyzed"
                            ])

                    assertThat
                        (labels (nothingCompared defaultSettings) everything)
                        (isEqualTo [ "No files were compared." ])

                    assertThat
                        (labels
                            (nothingCompared defaultSettings)
                            { everything with
                                Coverage = Scoped([], [])
                            })
                        (isEqualTo [ "Open a file to compare the files of its package." ])
            )
            test (
                "a folder that is read or cannot be read says so",
                fun _ ->
                    let labels state =
                        rowsAt [ { Folder = app; State = state } ] None |> List.map _.Label

                    assertThat (labels Loading) (isEqualTo [ "Comparing the files…" ])
                    assertThat (labels (Unavailable "No access.")) (isEqualTo [ "No access." ])
            )
            test (
                "several workspace folders each get a row that holds their groups",
                fun _ ->
                    let folders =
                        folderOf (comparison [ orders ])
                        @ [
                            {
                                Folder = { Name = "lib"; Root = "/lib" }
                                State = Loading
                            }
                        ]

                    let top = rowsAt folders None

                    assertThat (top |> List.map _.Label) (isEqualTo [ "app"; "lib" ])
                    assertThat (top |> List.map _.Description) (isEqualTo [ "1 group"; "comparing…" ])
                    assertThat (top |> List.map _.Target) (isEqualTo [ Group "/app"; Group "/lib" ])

                    assertThat (rowsAt folders (Some "/app") |> List.map _.Target) (isEqualTo [ Folded "/app\n0" ])
            )
            test (
                "a module's answer is read into the groups, the counts, and the files it skipped",
                fun _ ->
                    let response =
                        """{"report":{"minTokens":30,"minCopies":3,"filesCompared":3,"groupsFound":5,"groups":[
                        {"tokens":45,"repeatedTokens":90,"copies":[
                        {"filePath":"a.py","startLine":3,"endLine":9},{"filePath":"b.py","startLine":1,"endLine":7},
                        {"filePath":"c.py","startLine":2,"endLine":8}],"differences":[["x","y","z"]]}]},
                        "skipped":[{"fileName":"d.py","reason":"Syntax error"}]}"""

                    assertThat
                        (comparisonFromResponse response)
                        (isEqualTo (
                            Ok
                                {
                                    MinTokens = 30
                                    MinCopies = 3
                                    FilesCompared = 3
                                    GroupsFound = 5
                                    Groups =
                                        [
                                            group
                                                45
                                                [ copy "a.py" 3 9; copy "b.py" 1 7; copy "c.py" 2 8 ]
                                                [ [ "x"; "y"; "z" ] ]
                                        ]
                                    Skipped =
                                        [
                                            {
                                                FileName = "d.py"
                                                Reason = "Syntax error"
                                            }
                                        ]
                                    Waited = 0.0
                                }
                        ))
            )
            test (
                "a module's error is passed on, and an answer that is neither is named",
                fun _ ->
                    assertThat
                        (comparisonFromResponse """{"error":"files must be a list"}""")
                        (isEqualTo (Error "files must be a list"))

                    assertThat
                        (comparisonFromResponse "{}")
                        (isEqualTo (Error "the module returned neither a report nor an error"))

                    match comparisonFromResponse "not json" with
                    | Error reason ->
                        assertThat (reason.StartsWith "the module returned an unreadable response") (isEqualTo true)
                    | Ok _ -> failwith "an unreadable answer was read"
            )
            test (
                "the answers of several modules are one list, the most repeated code first",
                fun _ ->
                    let small = group 30 [ copy "a.ts" 1 4; copy "b.ts" 1 4; copy "c.ts" 1 4 ] []
                    let large = group 80 [ copy "a.py" 1 9; copy "b.py" 1 9; copy "c.py" 1 9 ] []

                    let many =
                        group 30 [ for index in 1..9 -> copy "m.py" (index * 10) (index * 10 + 3) ] []

                    let all =
                        together
                            defaultSettings
                            [
                                { comparison [ small ] with
                                    FilesCompared = 3
                                }
                                { comparison [ many; large ] with
                                    FilesCompared = 4
                                    GroupsFound = 30
                                }
                            ]

                    assertThat all.Groups (isEqualTo [ many; large; small ])
                    assertThat all.FilesCompared (isEqualTo 7)
                    assertThat all.GroupsFound (isEqualTo 31)
            )
            test (
                "groups that repeat as much are listed by where their first copy is, as the command line lists them",
                fun _ ->
                    // Both repeat 90 tokens: four copies of 30, and three of 45.
                    let short =
                        group 30 [ copy "a.py" 1 4; copy "a.py" 11 14; copy "a.py" 21 24; copy "a.py" 31 34 ] []

                    let long = group 45 [ copy "b.ts" 1 6; copy "c.ts" 1 6; copy "d.ts" 1 6 ] []

                    let all = together defaultSettings [ comparison [ long ]; comparison [ short ] ]

                    assertThat all.Groups (isEqualTo [ short; long ])
            )
            test (
                "no more groups are kept of several modules than one lists",
                fun _ ->
                    let groups first =
                        [
                            for index in first .. first + listedGroups - 1 ->
                                group index [ copy $"f%d{index}.py" 1 4; copy "g.py" 1 4; copy "h.py" 1 4 ] []
                        ]

                    let all =
                        together defaultSettings [ comparison (groups 100); comparison (groups 200) ]

                    assertThat (List.length all.Groups) (isEqualTo listedGroups)
                    assertThat (all.Groups |> List.map _.Tokens |> List.min) (isEqualTo 200)
                    assertThat all.GroupsFound (isEqualTo (listedGroups * 2))
            )
        ]
    )
