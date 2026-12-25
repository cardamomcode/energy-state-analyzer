// # Items
//
// Hands the rows of a tree (Tree/Rows.fs) to the editor: the tree items it shows and the provider it asks
// for them.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.Items

open Fable.Core.JsInterop

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Tree.Rows
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views

/// How the host is told that a row opens a file.
let private openCommand = "vscode.open"

/// What a row of a tree has no children of: the host's value for a leaf.
let private leaf = 0

/// What a row that holds others is shown as: opened, so that every folder's rows are in sight.
let private expanded = 2

/// What a row that holds rows that belong together is shown as: closed, so that the rows beside it stay in
/// sight.
let private collapsed = 1

/// The file of a target as the host names it.
let private uriOf (target: FileTarget) : obj =
    uriFromFilePath (let (Path file) = joinPath (Path target.InFolder) (Path target.RelativePath) in file)

/// What the host is told to open a file with, so that the lines are selected and in sight.
///
/// decision: the selection runs from the start of the first line to the start of the line after the last,
/// so the whole of the lines is marked whatever their length.
let private showing (lines: LineRange) : obj =
    createObj
        [
            "selection"
            ==> createObj
                    [
                        "start" ==> createObj [ "line" ==> lines.First - 1; "character" ==> 0 ]
                        "end" ==> createObj [ "line" ==> lines.Last; "character" ==> 0 ]
                    ]
        ]

/// The row as the host reads a tree item. A row that holds others carries the key of its rows, a folder's
/// path or what `Folded` names, so that the host's request for its children can be answered.
let private itemOf (row: Row) : obj =
    let item =
        createObj
            [
                "label" ==> row.Label
                "description" ==> row.Description
                "tooltip" ==> row.Tooltip
                "collapsibleState"
                ==> (match row.Target with
                     | Group _ -> expanded
                     | Folded _ -> collapsed
                     | Message
                     | File _
                     | Lines _ -> leaf)
            ]

    match row.Target with
    | File target ->
        let uri = uriOf target
        item?resourceUri <- uri
        item?command <- createObj [ "command" ==> openCommand; "title" ==> "Open"; "arguments" ==> [| uri |] ]
    | Lines(target, lines) ->
        let uri = uriOf target
        item?resourceUri <- uri

        item?command <-
            createObj
                [
                    "command" ==> openCommand
                    "title" ==> "Open"
                    "arguments" ==> [| uri; showing lines |]
                ]
    | Group key
    | Folded key -> item?rowsKey <- key
    | Message -> ()

    item

/// The provider of a tree. `rowsAt` gives the top rows for `None`, and for a key the rows of the row that
/// holds it: a folder's rows for its path.
let providerOf (changed: obj) (rowsAt: string option -> Row list) : obj =
    createObj
        [
            "onDidChangeTreeData" ==> emitterEvent changed
            "getTreeItem" ==> (fun (item: obj) -> item)
            "getChildren"
            ==> (fun (parent: obj) ->
                let key =
                    if isNull parent then
                        None
                    else
                        Some(unbox<string> parent?rowsKey)

                rowsAt key |> List.map itemOf |> List.toArray)
        ]
