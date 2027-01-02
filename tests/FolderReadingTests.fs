// # FolderReadingTests
//
// This suite covers how a view of the side bar reads the workspace folders: what it shows before, between and
// after the readings, and what becomes of a folder that cannot be read. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.FolderReadingTests

open System.Threading.Tasks

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Tree.FolderReading
open Energy.Extension.Tree.Rows

/// A folder by its name alone.
let private folder name : Folder = { Name = name; Root = "/" + name }

/// A folder in some state.
let private shown name state : Shown<string> = { Folder = folder name; State = state }

/// A reader whose states are words, and which fails on the folder named `broken`.
let private reader: FolderReader<string, string> =
    {
        Loading = "loading"
        Unavailable = fun reason -> "unavailable: " + reason
        Read =
            fun grammar root ->
                if root = "/broken" then
                    failwith "no access"
                else
                    Task.FromResult(grammar + " read " + root)
    }

/// Read folders by their names over what is shown, and collect the states after each update.
let private statesWhileReading getGrammar (before: Shown<string> list) (names: string list) =
    task {
        let mutable current = before
        let seen = ResizeArray<string list>()

        let update change =
            current <- change current
            seen.Add(current |> List.map _.State)

        do! readFolders reader getGrammar update (names |> List.map folder)
        return List.ofSeq seen
    }

/// Run the scenarios below; each case describes what the view shows while folders are read.
let tests =
    testList (
        "Reading the folders of a view",
        [
            testAsync (
                "each folder is shown as soon as it is read",
                fun _ ->
                    toAsync (
                        task {
                            let! seen = statesWhileReading (fun () -> Some "g") [] [ "a"; "b" ]

                            assertThat
                                seen
                                (isEqualTo
                                    [
                                        [ "loading"; "loading" ]
                                        [ "g read /a"; "loading" ]
                                        [ "g read /a"; "g read /b" ]
                                    ])
                        }
                    )
            )
            testAsync (
                "a repeated reading keeps what was shown, and leaves out a folder that is gone",
                fun _ ->
                    toAsync (
                        task {
                            let before = [ shown "gone" "old"; shown "a" "old" ]
                            let! seen = statesWhileReading (fun () -> Some "g") before [ "a"; "b" ]

                            assertThat (List.head seen) (isEqualTo [ "old"; "loading" ])
                        }
                    )
            )
            testAsync (
                "a reading that throws is shown, and the next folder is still read",
                fun _ ->
                    toAsync (
                        task {
                            let! seen = statesWhileReading (fun () -> Some "g") [] [ "broken"; "b" ]

                            match List.last seen with
                            | [ failed; read ] ->
                                assertThat (failed.StartsWith "unavailable: ") isTrue
                                assertThat (failed.Contains "no access") isTrue
                                assertThat read (isEqualTo "g read /b")
                            | other -> failwith $"expected two folders, got %A{other}"
                        }
                    )
            )
            testAsync (
                "without grammars a folder is unavailable",
                fun _ ->
                    toAsync (
                        task {
                            let! seen = statesWhileReading (fun () -> None) [] [ "a" ]

                            match List.last seen with
                            | [ state ] -> assertThat (state.Contains "not ready yet") isTrue
                            | other -> failwith $"expected one folder, got %A{other}"
                        }
                    )
            )
        ]
    )
