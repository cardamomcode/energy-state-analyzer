// # FolderReading
//
// How a view of the side bar reads the workspace folders one after the other, and shows each as soon as it
// is read. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Tree.FolderReading

open System.Threading.Tasks

open Energy.Extension.Tree.Rows

/// How a view reads one folder, and what it shows of a folder it has not read.
type FolderReader<'grammar, 'state> =
    {
        Loading: 'state
        /// The state of a folder that cannot be read, by the reason in words for the reader.
        Unavailable: string -> 'state
        /// Read the folder at a path.
        Read: 'grammar -> string -> Task<'state>
    }

/// What is shown while `folders` are read: what was shown of each before, or that it is loading.
///
/// decision: a repeated reading keeps the earlier rows until it has something to replace them with.
let private whileReading loading (folders: Folder list) (earlier: Shown<'state> list) : Shown<'state> list =
    folders
    |> List.map (fun folder ->
        earlier
        |> List.tryFind (fun shown -> shown.Folder.Root = folder.Root)
        |> Option.defaultValue { Folder = folder; State = loading })

/// The folders with one of them in a new state.
let private withState (folder: Folder) (state: 'state) (folders: Shown<'state> list) : Shown<'state> list =
    folders
    |> List.map (fun shown ->
        if shown.Folder.Root = folder.Root then
            { shown with State = state }
        else
            shown)

/// Read one folder.
///
/// invariant: a reading that throws or rejects becomes a state, so a view never stays on the message that it
/// is loading.
let private readOne (reader: FolderReader<'grammar, 'state>) grammar (folder: Folder) : Task<'state> =
    task {
        try
            return! reader.Read grammar folder.Root
        with error ->
            return reader.Unavailable(string<exn> error)
    }

/// Read every folder in turn. `update` changes what the view shows, once before the first folder is read and
/// once after each. `getGrammar` is asked anew for each folder, as the grammars may load meanwhile.
let readFolders
    (reader: FolderReader<'grammar, 'state>)
    (getGrammar: unit -> 'grammar option)
    (update: (Shown<'state> list -> Shown<'state> list) -> unit)
    (folders: Folder list)
    : Task<unit> =
    task {
        update (whileReading reader.Loading folders)

        for folder in folders do
            let! state =
                match getGrammar () with
                | Some grammar -> readOne reader grammar folder
                | None ->
                    Task.FromResult(reader.Unavailable "Energy State Analyzer is not ready yet. Try again in a moment.")

            update (withState folder state)
    }
