// # Reading
//
// Reads the high energy files of a workspace folder: collects the files in scope (Scope.fs), leaves out the
// generated and very large ones (Generated.fs), and analyzes the rest as the editor would.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Reading

open System.Threading.Tasks

open Energy.Core
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.EditorScan
open Energy.Extension.HighEnergyFiles.Editor
open Energy.Extension.HighEnergyFiles.Generated
open Energy.Extension.HighEnergyFiles.Model
open Energy.Extension.HighEnergyFiles.Scope
open Energy.Extension.Hotspots.History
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

/// Read a workspace folder, as the files open in the editor scope it.
let readFolder cache grammar (root: string) : Task<FolderState> =
    task {
        match Esaignore.loadIgnorePatterns root with
        | Error reason -> return Unavailable reason
        | Ok patterns ->
            let collected =
                collect
                    (currentLimits ())
                    {
                        Directory = Path root
                        Patterns = patterns
                    }
                    (openPaths ())

            // decision: a workspace folder that cannot be listed has nothing to rank, so it says why instead.
            if List.contains "" collected.Unreadable then
                return Unavailable "The workspace folder could not be read."
            else

                let! files, leftOut = sorted root collected.Files
                let! scanned = scanListed cache grammar root files

                return
                    match scanned with
                    | Error reason -> Unavailable reason
                    | Ok scan ->
                        Scanned
                            {
                                Files = scan.Files
                                Skipped = scan.Skipped
                                LeftOut = leftOut
                                Unreadable = collected.Unreadable
                                Coverage = collected.Coverage
                            }
    }
