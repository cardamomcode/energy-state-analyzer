// # Scope
//
// Which files the views of the side bar analyze. A small workspace folder is taken whole. In a large one the
// files that are open say what the reader works on: the package each belongs to, or else its folder and one
// level below, up to a number of files. It reads directories and nothing more, and knows nothing of the
// editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Scoping.Scope

open System.Collections.Generic

open Fable.Core

open Energy.Core
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Tree.Changes
open Energy.Extension.Tree.Rows

/// The files that make their directory a package, besides any F# project file.
let private markers =
    [ "package.json"; "Cargo.toml"; "pyproject.toml"; ".esaconfig.json" ]

/// How far the reading of a workspace folder goes.
type Limits =
    {
        /// The most files of one scope.
        FilesPerScope: int
        /// A folder with no more supported files than this is taken whole.
        SmallWorkspace: int
        /// The most directories the walk of one scope lists.
        Directories: int
        /// The most directories listed to decide whether a folder is small.
        ///
        /// decision: far above `Directories`, as a small workspace may well have thousands of folders, and
        /// taking it for a large one would leave it unranked until a file is opened.
        SmallWorkspaceDirectories: int
    }

/// The limits when the editor holds none.
let defaultLimits =
    {
        FilesPerScope = 500
        SmallWorkspace = 1000
        Directories = 2000
        SmallWorkspaceDirectories = 20_000
    }

/// A workspace folder and the patterns its `.esaignore` excludes.
type Root =
    {
        Directory: Path
        Patterns: string list
    }

/// What a collection covers.
type Coverage =
    | Whole
    /// The scopes of the open files, by path from the folder, and what was left out of them, in words.
    | Scoped of scopes: string list * notes: string list

/// The files to analyze, what they cover, and the folders that could not be read, by path from the folder.
type Collected =
    {
        Files: Path list
        Coverage: Coverage
        Unreadable: string list
    }

/// A directory to read from, and how far below it.
type private Area = { Top: Path; Depth: int }

/// What a walk has gathered.
type private Gathered =
    {
        Seen: HashSet<string>
        Files: ResizeArray<Path>
        mutable Full: bool
        Unentered: HashSet<string>
        Unreadable: HashSet<string>
        /// Which files count: the others are neither gathered nor counted against the limit.
        Wanted: Path -> bool
    }

let private nothing (wanted: Path -> bool) =
    {
        Wanted = wanted
        Seen = HashSet()
        Files = ResizeArray()
        Full = false
        Unentered = HashSet()
        Unreadable = HashSet()
    }

let private add (limit: int) (gathered: Gathered) (Path name as file) =
    if gathered.Wanted file && not (gathered.Seen.Contains name) then
        if gathered.Files.Count < limit then
            gathered.Seen.Add name |> ignore
            gathered.Files.Add file
        else
            gathered.Full <- true

[<Emit("$0.some((name) => $1.includes(name) || name.endsWith('.fsproj'))")>]
let private anyMarker (names: string array) (wanted: string array) : bool = nativeOnly

[<Import("readdirSync", "node:fs")>]
let private entryNames (directory: Path) : string array = nativeOnly

let private isPackage (directory: Path) : bool =
    try
        anyMarker (entryNames directory) (List.toArray markers)
    with _ ->
        false

/// A path from the folder, written with `/`.
let private fromRoot (root: Root) (path: Path) : string =
    (relativePath root.Directory path).Replace(pathSeparator, "/")

/// The supported files and the directories directly in a directory; one that cannot be read is noted.
let private listed (root: Root) (gathered: Gathered) (directory: Path) : Scan.Listing =
    match Scan.listDirectory root.Directory root.Patterns directory with
    | Ok listing -> listing
    | Error _ ->
        gathered.Unreadable.Add(fromRoot root directory) |> ignore
        { Files = []; Directories = [] }

/// The files of an area, nearest first, added to what was gathered. `enters` says which directories below
/// are part of it.
let private walk (limits: Limits) (root: Root) (enters: Path -> bool) (area: Area) (gathered: Gathered) =
    let pending = Queue<Path * int>()
    pending.Enqueue((area.Top, 0))
    let mutable listings = 0

    while pending.Count > 0 && not gathered.Full do
        let directory, depth = pending.Dequeue()
        let listing = listed root gathered directory
        listings <- listings + 1
        listing.Files |> List.iter (add limits.FilesPerScope gathered)

        for child in listing.Directories do
            if
                depth < area.Depth
                && listings + pending.Count < limits.Directories
                && enters child
            then
                pending.Enqueue((child, depth + 1))
            else
                let (Path name) = child
                gathered.Unentered.Add name |> ignore

/// The area an open file stands for: its package, whole, or else its own directory and one level below.
///
/// decision: the folder itself is never taken for a package. A package at the top of a large repository
/// holds nearly all of it.
let private areaOf (root: Root) (file: Path) : Area =
    let rec packageAbove (directory: Path) =
        if directory = root.Directory || dirname directory = directory then
            None
        elif isPackage directory then
            Some directory
        else
            packageAbove (dirname directory)

    match packageAbove (dirname file) with
    | Some package ->
        {
            Top = package
            Depth = System.Int32.MaxValue
        }
    | None -> { Top = dirname file; Depth = 1 }

/// An area's files: the open ones first, then those beside them, then the rest nearest first. A package
/// below is not entered; it joins when a file in it is open.
let private gather (limits: Limits) (root: Root) wanted (area: Area, opened: Path list) =
    let gathered = nothing wanted

    let supported (Path name as file) =
        (SupportedFiles.languageIdForFile name).IsSome
        && existsSync file
        && not (Esaignore.isIgnored file root.Directory root.Patterns)

    opened |> List.filter supported |> List.iter (add limits.FilesPerScope gathered)

    for directory in opened |> List.map dirname |> List.distinct do
        (listed root gathered directory).Files
        |> List.iter (add limits.FilesPerScope gathered)

    walk limits root (isPackage >> not) area gathered
    gathered

/// The name of an area in the view.
let private nameOf (root: Root) (area: Area) =
    match fromRoot root area.Top with
    | "" -> "top folder"
    | path -> path

/// What an area left out, in words, when it left anything out. A subfolder that is an area of its own,
/// among `scanned`, is not left out.
let private noteOf
    (limits: Limits)
    (root: Root)
    (scanned: Set<string>)
    (area: Area, gathered: Gathered)
    : string option =
    let name = nameOf root area

    let unscanned =
        gathered.Unentered
        |> Seq.filter (fun directory -> not (scanned.Contains directory))
        |> Seq.length

    if gathered.Full then
        Some $"%s{name}: stopped at %d{limits.FilesPerScope} files"
    elif unscanned > 0 then
        let subfolders = plural unscanned "subfolder"
        Some $"%s{name}: %d{unscanned} %s{subfolders} not scanned"
    else
        None

/// The folder whole, when it is small enough.
let private whole (limits: Limits) (root: Root) : Gathered option =
    let gathered = nothing (fun _ -> true)

    let everything =
        {
            Top = root.Directory
            Depth = System.Int32.MaxValue
        }

    walk
        { limits with
            FilesPerScope = limits.SmallWorkspace
            Directories = limits.SmallWorkspaceDirectories
        }
        root
        (fun _ -> true)
        everything
        gathered

    if gathered.Full || gathered.Unentered.Count > 0 then
        None
    else
        Some gathered

/// Whether a path from the folder, written with `/`, stays inside it. A file on another Windows drive has
/// no relative path, and is given by its own.
let isInside (path: string) : bool =
    let onADrive = path.Length > 1 && path[1] = ':'

    path <> ".."
    && not (path.StartsWith("../", System.StringComparison.Ordinal))
    && not onADrive

/// Collect the files to analyze in a folder, given the files that are open in the editor. `wanted` says, by
/// path from the folder, which files the caller ranks; whether the folder is small is decided by them all.
let collect (limits: Limits) (root: Root) (wanted: string -> bool) (openFiles: Path list) : Collected =
    let isWanted (file: Path) = wanted (fromRoot root file)

    match whole limits root with
    | Some gathered ->
        {
            Files = gathered.Files |> Seq.filter isWanted |> List.ofSeq
            Coverage = Whole
            Unreadable = List.ofSeq gathered.Unreadable
        }
    | None ->
        let areas =
            openFiles
            |> List.filter (fun file ->
                let path = fromRoot root file
                isInside path && changedByDeleting path)
            |> List.groupBy (areaOf root)
            |> List.map (fun (area, opened) -> area, gather limits root isWanted (area, opened))

        let scanned =
            areas
            |> List.map (fun (area, _) -> let (Path top) = area.Top in top)
            |> Set.ofList

        {
            Files =
                areas
                |> List.collect (fun (_, gathered) -> List.ofSeq gathered.Files)
                |> List.distinct
            Coverage = Scoped(areas |> List.map (fst >> nameOf root), areas |> List.choose (noteOf limits root scanned))
            Unreadable =
                areas
                |> List.collect (fun (_, gathered) -> List.ofSeq gathered.Unreadable)
                |> List.distinct
        }
