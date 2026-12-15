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

/// What the view shows, and what it needs to show it.
type View =
    {
        mutable State: HotspotsState
        mutable Root: string option
        mutable ExplorerBadges: bool
        /// The Explorer decorations of the ranked files, by path from the workspace folder.
        mutable Decorations: Map<string, Decoration>
        /// Counts the readings, so that one that was overtaken does not replace a newer one.
        mutable Reading: int
        Rows: obj
        Badges: obj
    }

/// The row of the view as the host reads a tree item.
let private itemOf (root: string option) (row: Row) : obj =
    let item =
        createObj
            [
                "label" ==> row.Label
                "description" ==> row.Description
                "tooltip" ==> row.Tooltip
                "collapsibleState" ==> leaf
            ]

    match root, row.FilePath with
    | Some folder, Some path ->
        let uri =
            uriFromFilePath (let (Path file) = joinPath (Path folder) (Path path) in file)

        item?resourceUri <- uri
        item?command <- createObj [ "command" ==> openCommand; "title" ==> "Open"; "arguments" ==> [| uri |] ]
    | _ -> ()

    item

/// The provider of the rows. Showing the view for the first time starts the first reading.
let treeProvider (startReading: unit -> unit) (view: View) : obj =
    createObj
        [
            "onDidChangeTreeData" ==> emitterEvent view.Rows
            "getTreeItem" ==> (fun (item: obj) -> item)
            "getChildren"
            ==> (fun (_parent: obj) ->
                if view.State = NotLoaded then
                    startReading ()

                rowsOf view.State |> List.map (itemOf view.Root) |> List.toArray)
        ]

/// A file's path from the workspace folder, written with `/`, or `None` outside the folder.
let private pathFromFolder (root: Path) (file: Path) : string option =
    let relative = relativePath root file

    if relative.StartsWith("..", System.StringComparison.Ordinal) then
        None
    else
        Some(relative.Replace(pathSeparator, "/"))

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
                match view.Root with
                | Some root when view.ExplorerBadges ->
                    pathFromFolder (Path root) (Path(uriFsPath uri))
                    |> Option.bind (fun path -> Map.tryFind path view.Decorations)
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
