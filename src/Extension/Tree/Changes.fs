// # Changes
//
// Which changes to the files of a workspace folder can change what a scan of it finds. It knows nothing of
// the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.Changes

open Energy.Core

/// The files that decide what is analyzed and how.
let private configurationFiles = Set.ofList [ ".esaconfig.json"; ".esaignore" ]

/// Whether a path, from its workspace folder and written with `/`, lies in a directory every scan skips.
let private isPruned (path: string) : bool =
    let parts = path.Split '/'

    parts
    |> Array.take (parts.Length - 1)
    |> Array.exists (fun part -> Set.contains part Scan.ignoredDirectoryNames)

/// Whether writing a file can change a scan: a supported file, or one that configures the analysis.
///
/// decision: a build writes into `obj`, `dist` and their like all the time, and nothing there is scanned, so
/// it starts no reading.
let changedByWriting (path: string) : bool =
    let name = path.Substring(path.LastIndexOf '/' + 1)

    not (isPruned path)
    && (Set.contains name configurationFiles
        || (SupportedFiles.languageIdForFile name).IsSome)

/// Whether deleting a path can change a scan.
///
/// decision: any path outside a skipped directory counts, as the host reports the deletion of a folder by
/// the folder's own path, which says nothing of the files that were in it.
let changedByDeleting (path: string) : bool =
    not (isPruned path) && not (Set.contains path Scan.ignoredDirectoryNames)
