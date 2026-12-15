// # HotspotsProviders
//
// What the editor asks of the hotspots view: the rows of its tree, and the badges the Explorer shows beside
// hotspot files. Both read the same state, `View`, which HotspotsView.fs fills; the rows and badges
// themselves are decided in HotspotsModel.fs.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.HotspotsProviders

open Fable.Core.JsInterop

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.HotspotsModel
open Energy.Extension.Vscode.Document
open Energy.Extension.Vscode.Presentation
open Energy.Extension.Vscode.Views

/// How the host is told that a row opens a file.
let private openCommand = "vscode.open"

/// What a row of the view has no children of: the host's value for a leaf.
let private leaf = 0

/// What a row that holds others is shown as: opened, so that every folder's hotspots are in sight.
let private expanded = 2

/// What the view shows, and what it needs to show it.
type View =
    {
        mutable Phase: Phase
        mutable ExplorerBadges: bool
        Rows: obj
        Badges: obj
    }

/// The row of the view as the host reads a tree item. A row that holds others carries its folder's path, so
/// that the host's request for its children can be answered.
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

/// The provider of the rows. Showing the view for the first time starts the first reading.
let treeProvider (startReading: unit -> unit) (view: View) : obj =
    createObj
        [
            "onDidChangeTreeData" ==> emitterEvent view.Rows
            "getTreeItem" ==> (fun (item: obj) -> item)
            "getChildren"
            ==> (fun (parent: obj) ->
                if view.Phase = NotStarted then
                    startReading ()

                let rows =
                    if isNull parent then
                        topRows view.Phase
                    else
                        rowsInGroup view.Phase parent?folderRoot

                rows |> List.map itemOf |> List.toArray)
        ]

/// The color a decoration is shown in.
let private colorOf (heat: Heat) : obj =
    match heat with
    | Hot -> themeColor "list.errorForeground"
    | Warm -> themeColor "list.warningForeground"

/// The provider of the Explorer's badges: a hotspot file gets a badge, and the folders above it the color.
let decorationProvider (view: View) : obj =
    createObj
        [
            "onDidChangeFileDecorations" ==> emitterEvent view.Badges
            "provideFileDecoration"
            ==> (fun (uri: obj) ->
                match view.Phase with
                | Showing folders when view.ExplorerBadges ->
                    folderHolding folders (Path(uriFsPath uri))
                    |> Option.bind (fun (folder, path) -> Map.tryFind path folder.Decorations)
                    |> Option.map (fun decoration ->
                        createObj
                            [
                                "badge" ==> decoration.Badge
                                "tooltip" ==> decoration.Tooltip
                                "color" ==> colorOf decoration.Heat
                                "propagate" ==> true
                            ])
                    |> Option.toObj
                | _ -> null)
        ]
