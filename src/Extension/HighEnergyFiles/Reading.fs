// # Reading
//
// Reads the high energy files of a workspace folder: analyzes the files in scope as the editor would
// (EditorScan.fs).
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.HighEnergyFiles.Reading

open System.Threading.Tasks

open Energy.Extension.EditorScan
open Energy.Extension.HighEnergyFiles.Model

/// Read a workspace folder, as the files open in the editor scope it.
let readFolder cache grammar (root: string) : Task<FolderState> =
    task {
        let! scanned = scanScoped cache grammar root (fun _ -> true)

        return
            match scanned with
            | Error reason -> Unavailable reason
            | Ok(scan, cover) ->
                Scanned
                    {
                        Files = scan.Files
                        Skipped = scan.Skipped
                        Cover = cover
                    }
    }
