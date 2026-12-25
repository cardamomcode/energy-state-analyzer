// # Model
//
// What the duplicates view shows: the code of a workspace folder that is written in several places, the
// group that repeats the most first, and under each group the places it occurs in. It knows nothing of the
// editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Model

open Energy.Extension.Duplicates.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.Tree.Rows

/// What a comparison of a folder gave.
type Compared =
    {
        Comparison: Comparison
        /// How much of the folder was compared.
        Cover: Cover
    }

/// What the view knows of one workspace folder.
type FolderState =
    | Loading
    /// The folder cannot be compared, and why, in words for the reader.
    | Unavailable of string
    | Found of Compared

/// A workspace folder with what the view knows of it.
type FolderDuplicates = { Folder: Folder; State: FolderState }

/// The scopes the folders were compared by, as the header of the view names them.
let scopesOf (folders: FolderDuplicates list) : string =
    folders
    |> List.choose (fun shown ->
        match shown.State with
        | Found found -> Some found.Cover
        | Loading
        | Unavailable _ -> None)
    |> scopeOf

/// What separates a folder's path from the number of a group in the key of the group's rows. No path holds
/// a line break, so a key is never a folder's path.
let private keySeparator = "\n"

/// The key a tree knows the copies of a group by: the folder and the group's place in its list.
let private keyOf (root: string) (index: int) : string = $"%s{root}%s{keySeparator}%d{index}"

/// The file name of a path written with `/`.
let private nameOf (path: string) : string =
    path.Substring(path.LastIndexOf '/' + 1)

/// The lines of a copy, as a reader writes them.
let private linesOf (copy: Copy) : string =
    if copy.StartLine = copy.EndLine then
        $"line %d{copy.StartLine}"
    else
        $"lines %d{copy.StartLine}–%d{copy.EndLine}"

/// How many files a group's row names.
let private namedFiles = 3

/// What a group is called: the files its copies are in, each once and in the order of the copies.
let private labelOf (group: DuplicateGroup) : string =
    let files =
        group.Copies |> List.map (fun copy -> nameOf copy.FilePath) |> List.distinct

    let named = files |> List.truncate namedFiles |> String.concat ", "

    match List.length files - namedFiles with
    | more when more > 0 -> $"%s{named} + %d{more} more"
    | _ -> named

/// How many of the names that differ a tooltip lists.
let private namedDifferences = 5

/// What the copies of a group disagree on: for each name that differs, what the copies call it.
let private differencesOf (group: DuplicateGroup) : string list =
    match group.Differences with
    | [] -> [ "The copies are the same text." ]
    | differences ->
        let named =
            differences
            |> List.truncate namedDifferences
            |> List.map (List.distinct >> String.concat " / ")

        let more =
            match List.length differences - namedDifferences with
            | count when count > 0 -> [ $"… and %d{count} more" ]
            | _ -> []

        "The copies differ in:" :: named @ more

/// The tooltip of a group: how much it repeats, where, and what its copies disagree on.
let private tooltipOf (group: DuplicateGroup) : string =
    let count = List.length group.Copies
    let places = plural count "place"

    let copies =
        group.Copies |> List.map (fun copy -> $"%s{copy.FilePath}, %s{linesOf copy}")

    $"%d{group.Tokens} tokens in %d{count} %s{places}: %d{group.RepeatedTokens} repeated."
    :: copies
    @ differencesOf group
    |> String.concat "\n"

/// The row of one group, which holds the rows of its copies.
let private groupRow (root: string) (index: int) (group: DuplicateGroup) : Row =
    let count = List.length group.Copies

    {
        Label = labelOf group
        Description = $"%d{count} × %d{group.Tokens} tokens"
        Tooltip = tooltipOf group
        Target = Folded(keyOf root index)
    }

/// The row of one copy, which shows its lines when chosen.
let private copyRow (root: string) (copy: Copy) : Row =
    let directory =
        match copy.FilePath.LastIndexOf '/' with
        | -1 -> ""
        | at -> copy.FilePath.Substring(0, at) + " · "

    {
        Label = nameOf copy.FilePath
        Description = directory + linesOf copy
        Tooltip = $"%s{copy.FilePath}, %s{linesOf copy}"
        Target =
            Lines(
                {
                    InFolder = root
                    RelativePath = copy.FilePath
                },
                {
                    First = copy.StartLine
                    Last = copy.EndLine
                }
            )
    }

/// What stands in place of the groups when there are none.
///
/// decision: a comparison says that nothing is written several times only when it compared every file.
let private noneFound (found: Compared) : Row =
    let comparison = found.Comparison

    if nothingInScope found.Cover then
        message "Open a file to compare the files of its package."
    elif comparison.FilesCompared = 0 then
        message "No files were compared."
    elif speaksForAll found.Cover && List.isEmpty comparison.Skipped then
        message $"No code is written in %d{comparison.MinCopies} places or more."
    else
        message $"No code in the files that were compared is written in %d{comparison.MinCopies} places or more."

/// The rows for a folder in a state: its groups, or a message, then what was left out.
let private rowsOf (root: string) (state: FolderState) : Row list =
    match state with
    | Loading -> [ message "Comparing the files…" ]
    | Unavailable reason -> [ message reason ]
    | Found found ->
        let comparison = found.Comparison

        let rows =
            match comparison.Groups with
            | [] -> [ noneFound found ]
            | groups -> groups |> List.mapi (groupRow root)

        let more =
            match comparison.GroupsFound - List.length comparison.Groups with
            | unlisted when unlisted > 0 ->
                let others = plural unlisted "group"
                [ message $"… and %d{unlisted} more %s{others}" ]
            | _ -> []

        rows
        @ more
        @ coverageRows found.Cover
        @ skippedRowsOf "left out of the comparison" comparison.Skipped

/// What a folder's row says of it.
let private summaryOf (state: FolderState) : string =
    match state with
    | Loading -> "comparing…"
    | Unavailable _ -> "unavailable"
    | Found found when nothingInScope found.Cover -> "nothing in scope"
    | Found found ->
        let count = found.Comparison.GroupsFound
        let groups = plural count "group"
        $"%d{count} %s{groups}"

/// The folders as the parts of a tree.
let sectionsOf (folders: FolderDuplicates list) : Section list =
    folders
    |> List.map (fun folder ->
        {
            Folder = folder.Folder
            Summary = summaryOf folder.State
            Rows = rowsOf folder.Folder.Root folder.State
        })

/// The copies of the group a key names, as rows.
let private copiesAt (folders: FolderDuplicates list) (key: string) : Row list =
    folders
    |> List.collect (fun folder ->
        match folder.State with
        | Found found ->
            found.Comparison.Groups
            |> List.indexed
            |> List.filter (fun (index, _) -> keyOf folder.Folder.Root index = key)
            |> List.collect (fun (_, group) -> group.Copies |> List.map (copyRow folder.Folder.Root))
        | Loading
        | Unavailable _ -> [])

/// The rows of the tree: at the top for `None`, and for a key the rows of the row that holds it, which is a
/// workspace folder's or a group's.
let rowsAt (folders: FolderDuplicates list) (key: string option) : Row list =
    match key with
    | None -> topOf "Open a folder to see its duplicates." (sectionsOf folders)
    | Some held when held.Contains keySeparator -> copiesAt folders held
    | Some root -> insideOf root (sectionsOf folders)
