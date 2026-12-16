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

/// The row as the host reads a tree item. A row that holds others carries its folder's path, so that the
/// host's request for its children can be answered.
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
                     | Message
                     | File _ -> leaf)
            ]

    match row.Target with
    | File target ->
        let uri =
            uriFromFilePath (let (Path file) = joinPath (Path target.InFolder) (Path target.RelativePath) in file)

        item?resourceUri <- uri
        item?command <- createObj [ "command" ==> openCommand; "title" ==> "Open"; "arguments" ==> [| uri |] ]
    | Group root -> item?folderRoot <- root
    | Message -> ()

    item

/// The provider of a tree. `rowsAt` gives the top rows for `None`, and a folder's rows for its path.
let providerOf (changed: obj) (rowsAt: string option -> Row list) : obj =
    createObj
        [
            "onDidChangeTreeData" ==> emitterEvent changed
            "getTreeItem" ==> (fun (item: obj) -> item)
            "getChildren"
            ==> (fun (parent: obj) ->
                let folder =
                    if isNull parent then
                        None
                    else
                        Some(unbox<string> parent?folderRoot)

                rowsAt folder |> List.map itemOf |> List.toArray)
        ]
