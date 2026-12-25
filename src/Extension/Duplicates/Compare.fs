// # Compare
//
// Compares files of a workspace folder with each other: reads them, hands the files of each language to
// that language's module (Exchange.fs), and puts the answers together. Nothing here imports the editor, so
// it is tested under plain Node with the packaged modules.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Compare

open System.Threading.Tasks

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.Duplicates.Exchange
open Energy.Extension.Duplicates.Requests
open Energy.Extension.Grammar
open Energy.Extension.WorkspaceAnalysis

/// How many files are read before the editor's other work is given the chance to run.
let private filesBetweenYields = 50

/// A file's path from a directory, written with `/`.
let private pathFrom (directory: Path) (file: Path) : string =
    (relativePath directory file).Replace(pathSeparator, "/")

/// Read one file for the module of its language, which is named with it.
///
/// decision: the test-file check knows the file by its path from its project's naming root, as an analysis
/// of the open file does, and the report by its path from the workspace folder, where the rows are shown.
let private readOne (root: Path) (located: Energy.Core.Scan.ProjectFile) : Result<string * SentFile, SkippedFile> =
    let (Path absolute) = located.File
    let fileName = pathFrom root located.File

    let skip reason =
        Error { FileName = fileName; Reason = reason }

    match
        Energy.Core.SupportedFiles.languageIdForFile absolute
        |> Option.bind (fun languageId ->
            Map.tryFind languageId moduleNames |> Option.map (fun name -> languageId, name))
    with
    | None -> skip "Unsupported file type"
    | Some(languageId, _) ->
        match Energy.Core.NodeInterop.readFileSyncSafe located.File (Encoding "utf8") with
        | Error reason -> skip reason
        | Ok source ->
            Ok(
                languageId,
                {
                    FileName = fileName
                    ProjectPath = pathFrom (Energy.Core.Config.namingRoot located.Project) located.File
                    Source = source
                }
            )

/// Read the files, giving the editor the chance to run between them.
let private readAll (root: Path) (located: Energy.Core.Scan.ProjectFile list) =
    task {
        let read = ResizeArray<Result<string * SentFile, SkippedFile>>()

        for index, file in List.indexed located do
            if index % filesBetweenYields = 0 then
                do! yieldToHost ()

            read.Add(readOne root file)

        return List.ofSeq read
    }

/// The files of one module, with a language of theirs to load it by.
type private ModuleFiles =
    {
        LanguageId: string
        Files: SentFile list
    }

/// The files by the module that compares them. Two languages of one module, as TypeScript and TSX, are
/// compared together.
let private byModule (read: (string * SentFile) list) : ModuleFiles list =
    read
    |> List.groupBy (fun (languageId, _) -> Map.find languageId moduleNames)
    |> List.map (fun (_, files) ->
        {
            LanguageId = fst (List.head files)
            Files = List.map snd files
        })

/// Have one module compare its files.
///
/// tradeoff: the module compares all its files in one call, which the editor waits for. The files a view
/// sends are bounded by its scope (Scoping/Scope.fs), and how long the call took is told with its answer.
let private compareModule
    grammar
    (settings: DuplicateSettings)
    (files: ModuleFiles)
    : Task<Result<Comparison, string>> =
    task {
        let! loaded = getOrLoadLanguage files.LanguageId grammar
        do! yieldToHost ()

        return
            match loaded with
            | Error error -> Error(analysisErrorMessage error)
            | Ok None -> Ok(nothingCompared settings)
            | Ok(Some language) ->
                // Only the call is timed: loading the module and reading the files give the editor its turn.
                let watch = System.Diagnostics.Stopwatch.StartNew()

                askComparison language settings files.Files
                |> Result.map (fun compared ->
                    { compared with
                        Waited = watch.Elapsed.TotalMilliseconds
                    })
    }

/// Have every module compare its files, stopping at the first that cannot.
let private compareEach grammar settings (modules: ModuleFiles list) : Task<Result<Comparison list, string>> =
    task {
        let mutable outcome = Ok []

        for files in modules do
            match outcome with
            | Error _ -> ()
            | Ok parts ->
                let! part = compareModule grammar settings files
                outcome <- part |> Result.map (fun compared -> parts @ [ compared ])

        return outcome
    }

/// Compare these files of a workspace folder with each other.
///
/// invariant: a file that cannot be read or parsed is reported in `Skipped`, and the others are still
/// compared. A module that cannot be loaded or asked is the error, since leaving out a whole language would
/// show a list that looks complete.
/// invariant: files a nested project's `.esaignore` excludes are left out.
let compareFiles
    grammar
    (root: Path)
    (settings: DuplicateSettings)
    (files: Path list)
    : Task<Result<Comparison, string>> =
    task {
        match Energy.Core.Scan.withProjects root files with
        | Error reason -> return Error reason
        | Ok located ->
            let! read = readAll root located

            let unread =
                read
                |> List.choose (function
                    | Error skipped -> Some skipped
                    | Ok _ -> None)

            let sent =
                read
                |> List.choose (function
                    | Ok file -> Some file
                    | Error _ -> None)

            let! compared = compareEach grammar settings (byModule sent)

            return
                compared
                |> Result.map (fun parts ->
                    let all = together settings parts

                    { all with
                        Skipped = unread @ all.Skipped
                    })
    }
