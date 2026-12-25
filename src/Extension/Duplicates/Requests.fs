// # Requests
//
// How a language's module is asked for the duplicates of its files: the JSON request, and the types its
// response is read into (Exchange.fs). The comparison itself is the module's
// (crates/esa-wasm/src/duplicates.rs), the same code the command line's `--duplicates` runs. It knows nothing
// of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Requests

open Fable.Core.JsInterop

open Energy.Extension.WorkspaceAnalysis

/// What counts as a duplicate, as the editor's settings have it.
type DuplicateSettings =
    {
        /// The fewest tokens a piece of code needs to be compared at all.
        MinTokens: int
        /// The fewest places a piece must occur in to be listed.
        MinCopies: int
        /// Whether test files are compared too.
        IncludeTestFiles: bool
    }

/// What a setting is when the editor holds none; the command line's defaults.
let defaultSettings: DuplicateSettings =
    {
        MinTokens = 30
        MinCopies = 3
        IncludeTestFiles = false
    }

/// How many groups a folder lists, as the command line's report does.
let listedGroups = 20

/// A file as a module is sent it.
type SentFile =
    {
        /// The path from the workspace folder, written with `/`: what the report calls the file.
        FileName: string
        /// The path from the root of the file's project, which decides whether it is a test file.
        ProjectPath: string
        Source: string
    }

/// One place a piece of code occurs in.
type Copy =
    {
        /// The path from the workspace folder, written with `/`.
        FilePath: string
        StartLine: int
        EndLine: int
    }

/// Code that is written in several places.
type DuplicateGroup =
    {
        /// The tokens of one copy.
        Tokens: int
        /// The tokens that would go if one copy were kept: what groups are ordered by.
        RepeatedTokens: int
        Copies: Copy list
        /// For each name that is not the same in every copy, what each copy calls it.
        Differences: string list list
    }

/// What a comparison of files found.
type Comparison =
    {
        MinTokens: int
        MinCopies: int
        FilesCompared: int
        /// How many groups there are, listed or not.
        GroupsFound: int
        /// The groups that repeat the most code, the one that repeats the most first.
        Groups: DuplicateGroup list
        /// The files that could not be compared, each with why.
        Skipped: SkippedFile list
        /// How long the modules took to compare, in milliseconds: the time the editor waited and did
        /// nothing else.
        Waited: float
    }

/// A comparison of no files.
let nothingCompared (settings: DuplicateSettings) : Comparison =
    {
        MinTokens = settings.MinTokens
        MinCopies = settings.MinCopies
        FilesCompared = 0
        GroupsFound = 0
        Groups = []
        Skipped = []
        Waited = 0.0
    }

/// The request that compares files with each other and asks for the groups that repeat the most.
let compareRequest (settings: DuplicateSettings) (files: SentFile list) : string =
    createObj
        [
            "files"
            ==> (files
                 |> List.map (fun file ->
                     createObj
                         [
                             "fileName" ==> file.FileName
                             "projectPath" ==> file.ProjectPath
                             "source" ==> file.Source
                         ])
                 |> List.toArray)
            "minTokens" ==> settings.MinTokens
            "minCopies" ==> settings.MinCopies
            "includeTestFiles" ==> settings.IncludeTestFiles
            "top" ==> listedGroups
        ]
    |> Fable.Core.JS.JSON.stringify

/// The order groups are listed in: the most repeated code first, then where the first copy is.
///
/// invariant: this is the order of the command line's `--duplicates`
/// (crates/esa-core/src/duplicates/groups.rs), so the view lists the same groups in the same order.
let private listedBefore (left: DuplicateGroup) (right: DuplicateGroup) : int =
    let place (group: DuplicateGroup) =
        group.Copies
        |> List.tryHead
        |> Option.map (fun copy -> copy.FilePath, copy.StartLine)

    match compare right.RepeatedTokens left.RepeatedTokens with
    | 0 -> compare (place left) (place right)
    | more -> more

/// The comparisons of the files of each language as one: every group, in the order of one comparison.
///
/// decision: code in two languages is never a copy of each other, so the groups of each language's module
/// are all the groups there are, and putting them together loses nothing.
/// invariant: each part holds its own first `listedGroups` groups, so the first `listedGroups` of them all
/// are among those.
let together (settings: DuplicateSettings) (parts: Comparison list) : Comparison =
    { nothingCompared settings with
        FilesCompared = parts |> List.sumBy _.FilesCompared
        GroupsFound = parts |> List.sumBy _.GroupsFound
        Groups =
            parts
            |> List.collect _.Groups
            |> List.sortWith listedBefore
            |> List.truncate listedGroups
        Skipped = parts |> List.collect _.Skipped
        Waited = parts |> List.sumBy _.Waited
    }
