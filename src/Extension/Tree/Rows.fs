// # Rows
//
// What the trees of the Energy State side bar are made of: rows, the workspace folders they are grouped by,
// and the rows the trees show alike. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.Rows

open Energy.Extension.WorkspaceAnalysis

/// A workspace folder, by the name the editor shows for it and its path.
type Folder = { Name: string; Root: string }

/// A workspace folder with what a view knows of it.
type Shown<'state> = { Folder: Folder; State: 'state }

/// What a row does when it is chosen, or shows when it is opened.
type Target =
    /// Nothing: a message.
    | Message
    /// A file, by the folder it is in and its path from it.
    | File of FileTarget
    /// A workspace folder, which holds the rows of its own, by its path.
    | Group of string
    /// Some lines of a file, which choosing the row shows.
    | Lines of FileTarget * LineRange
    /// Rows that belong together, held by a row that is shown closed, by the key their tree knows them by.
    | Folded of string

/// A file by the workspace folder that holds it and its path from there.
and FileTarget =
    {
        InFolder: string
        RelativePath: string
    }

/// The first and the last of some lines of a file, counted from 1.
and LineRange = { First: int; Last: int }

/// One row of a tree.
type Row =
    {
        Label: string
        Description: string
        Tooltip: string
        Target: Target
    }

/// A row that only says something.
let message (text: string) : Row =
    {
        Label = text
        Description = ""
        Tooltip = text
        Target = Message
    }

/// A word in the singular or plural, as the count asks.
let plural (count: int) (word: string) = if count = 1 then word else word + "s"

/// The file name and the directory of a path written with `/`.
let private splitPath (path: string) : string * string =
    match path.LastIndexOf '/' with
    | -1 -> path, ""
    | at -> path.Substring(at + 1), path.Substring(0, at)

/// What a file's row says of it.
type FileText =
    {
        /// The numbers the file is ranked by.
        RankedBy: string
        Tooltip: string
    }

/// The row of a file: its name, then its directory and what it is ranked by.
let fileRow (file: FileTarget) (text: FileText) : Row =
    let name, directory = splitPath file.RelativePath

    {
        Label = name
        Description =
            if directory = "" then
                text.RankedBy
            else
                directory + " · " + text.RankedBy
        Tooltip = text.Tooltip
        Target = File file
    }

/// How many skipped files a tooltip names.
let private namedSkipped = 10

/// The row that says which files could not be analyzed, when there are any. `leftOutOf` says what they are
/// missing from.
let skippedRowsOf (leftOutOf: string) (skipped: SkippedFile list) : Row list =
    match skipped with
    | [] -> []
    | _ ->
        let count = List.length skipped
        let files = plural count "file"

        let named =
            skipped
            |> List.truncate namedSkipped
            |> List.map (fun left -> left.FileName + ": " + left.Reason)

        let more =
            if count > namedSkipped then
                [ $"… and %d{count - namedSkipped} more" ]
            else
                []

        [
            {
                Label = $"%d{count} %s{files} could not be analyzed"
                Description = leftOutOf
                Tooltip = String.concat "\n" (named @ more)
                Target = Message
            }
        ]

/// The row that says which files a ranking leaves out, when there are any.
let skippedRows (skipped: SkippedFile list) : Row list =
    skippedRowsOf "left out of the ranking" skipped

/// A workspace folder's part of a tree.
type Section =
    {
        Folder: Folder
        /// What the folder's row says of it.
        Summary: string
        Rows: Row list
    }

/// The rows at the top of a tree. One workspace folder shows its rows directly; several each get a row that
/// holds theirs; with none, `noFolder` says so.
let topOf (noFolder: string) (sections: Section list) : Row list =
    match sections with
    | [] -> [ message noFolder ]
    | [ only ] -> only.Rows
    | _ ->
        sections
        |> List.map (fun section ->
            {
                Label = section.Folder.Name
                Description = section.Summary
                Tooltip = section.Folder.Root
                Target = Group section.Folder.Root
            })

/// The rows inside the row of a workspace folder.
let insideOf (root: string) (sections: Section list) : Row list =
    sections
    |> List.filter (fun section -> section.Folder.Root = root)
    |> List.collect _.Rows
