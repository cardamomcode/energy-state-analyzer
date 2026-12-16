// # Providers
//
// What the editor asks of the hotspots view: the rows of its tree, and the badges the Explorer shows beside
// hotspot files. Both read the same state, `View`, which Hotspots/View.fs fills; the rows and badges
// themselves are decided in Hotspots/Model.fs.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.Providers

open Fable.Core.JsInterop

open Energy.Core.Paths
open Energy.Extension.Hotspots.Model
open Energy.Extension.Tree.Items
open Energy.Extension.Vscode.Document
open Energy.Extension.Vscode.Views

/// What the view shows, and what it needs to show it.
type View =
    {
        mutable Phase: Phase
        mutable ExplorerBadges: bool
        Rows: obj
        Badges: obj
    }

/// The provider of the rows. Showing the view for the first time starts the first reading.
let treeProvider (startReading: unit -> unit) (view: View) : obj =
    providerOf view.Rows (fun folder ->
        if view.Phase = NotStarted then
            startReading ()

        match folder with
        | None -> topRows view.Phase
        | Some root -> rowsInGroup view.Phase root)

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
