// # Selection
//
// The files a view analyzes of a workspace folder: those in scope (Scope.fs), without the generated and very
// large ones (Generated.fs), and what that covers (Cover.fs).
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Scoping.Selection

open System.Threading.Tasks

open Energy.Core
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Hotspots.History
open Energy.Extension.Scoping.Cover
open Energy.Extension.Scoping.Editor
open Energy.Extension.Scoping.Generated
open Energy.Extension.Scoping.Scope
open Energy.Extension.Vscode.Views

/// The paths `.gitattributes` calls generated among these files, when there is a `git` to ask.
let private byAttribute (root: string) (paths: string list) : Task<Set<string>> =
    task {
        let! resolved = resolvedGitPath ()

        match gitCommand (isWindows ()) resolved with
        | Error _ -> return Set.empty
        | Ok git -> return! generatedByAttribute { Git = git; Directory = root } paths
    }

/// Split the files into those to analyze and those left out, each with why.
let private sorted (root: string) (files: Path list) : Task<Path list * string list> =
    task {
        let pathOf (file: Path) =
            (relativePath (Path root) file).Replace(pathSeparator, "/")

        let! attributed = byAttribute root (List.map pathOf files)

        let judged =
            files
            |> List.map (fun file ->
                let why =
                    if attributed.Contains(pathOf file) then
                        Some "generated"
                    else
                        whyLeftOut file

                file, why)

        return
            judged
            |> List.choose (fun (file, why) -> if why.IsNone then Some file else None),
            judged
            |> List.choose (fun (file, why) -> why |> Option.map (fun reason -> pathOf file + ": " + reason))
    }

/// The files to analyze, and what they cover.
type Selection = { Files: Path list; Cover: Cover }

/// Select the files of a workspace folder, as the files open in the editor scope it. `wanted` says, by path
/// from the folder, which files the caller ranks.
let selectFiles (root: string) (wanted: string -> bool) : Task<Result<Selection, string>> =
    task {
        match Esaignore.loadIgnorePatterns root with
        | Error reason -> return Error reason
        | Ok patterns ->
            let collected =
                collect
                    (currentLimits ())
                    {
                        Directory = Path root
                        Patterns = patterns
                    }
                    wanted
                    (openPaths ())

            // decision: a workspace folder that cannot be listed has nothing to rank, so it says why instead.
            if List.contains "" collected.Unreadable then
                return Error "The workspace folder could not be read."
            else

                let! files, leftOut = sorted root collected.Files

                return
                    Ok
                        {
                            Files = files
                            Cover =
                                {
                                    Coverage = collected.Coverage
                                    LeftOut = leftOut
                                    Unreadable = collected.Unreadable
                                }
                        }
    }
