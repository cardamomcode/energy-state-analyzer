// # Cover
//
// What a ranking of a scope covers, and what it says of what it does not. It knows nothing of the editor, so
// it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Scoping.Cover

open Energy.Extension.Scoping.Scope
open Energy.Extension.Tree.Rows

/// How much of a workspace folder a ranking analyzed.
type Cover =
    {
        Coverage: Coverage
        /// The generated and very large files that were not analyzed, each with why.
        LeftOut: string list
        /// The folders in scope that could not be read.
        Unreadable: string list
    }

/// The cover of a folder that was taken whole, with nothing left out.
let everything =
    {
        Coverage = Whole
        LeftOut = []
        Unreadable = []
    }

/// Whether a ranking speaks for every supported file of its folder, as far as the scope goes.
let speaksForAll (cover: Cover) : bool =
    cover.Coverage = Whole
    && List.isEmpty cover.LeftOut
    && List.isEmpty cover.Unreadable

/// Whether the folder is large and none of its files is open.
let nothingInScope (cover: Cover) : bool =
    match cover.Coverage with
    | Scoped([], _) -> true
    | _ -> false

/// How many left-out files or unread folders a tooltip names.
let private namedInTooltip = 10

/// A row that counts what was left out and names it in its tooltip, or none when nothing was.
let private countRow (label: int -> string) (names: string list) : Row list =
    match names with
    | [] -> []
    | _ ->
        [
            {
                Label = label (List.length names)
                Description = ""
                Tooltip = names |> List.truncate namedInTooltip |> String.concat "\n"
                Target = Message
            }
        ]

/// The rows that say what a ranking does not cover.
let coverageRows (cover: Cover) : Row list =
    let notes =
        match cover.Coverage with
        | Whole -> []
        | Scoped(_, notes) -> notes |> List.map message

    let leftOut count =
        let files = plural count "file"
        $"%d{count} generated or very large %s{files} left out"

    let unread count =
        let folders = plural count "folder"
        $"%d{count} %s{folders} could not be read"

    notes @ countRow leftOut cover.LeftOut @ countRow unread cover.Unreadable

/// What the header of a view says it covers: the scopes of the open files, or nothing when every folder was
/// taken whole.
let scopeOf (covers: Cover list) : string =
    covers
    |> List.collect (fun cover ->
        match cover.Coverage with
        | Whole -> []
        | Scoped(scopes, _) -> scopes)
    |> List.distinct
    |> String.concat ", "
