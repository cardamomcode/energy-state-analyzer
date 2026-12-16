// # Exchange
//
// Asks the hotspots module (crates/esa-wasm/src/hotspots.rs) the requests of Requests.fs and reads its
// answers into their types, passing the module's own error on. It knows nothing of the editor, so it is
// tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Hotspots.Exchange

open Fable.Core
open Fable.Core.JsInterop

open Energy.Extension.Hotspots.Requests
open Energy.Extension.Scoping.Cover
open Energy.Extension.LoadedLanguage

[<Emit("JSON.parse($0)")>]
let private parse (text: string) : obj = nativeOnly

[<Emit("typeof $0 === 'string'")>]
let private isText (value: obj) : bool = nativeOnly

[<Emit("Array.isArray($0) ? $0 : []")>]
let private items (value: obj) : obj array = nativeOnly

/// Read a response, passing the module's own error on and naming a response that is neither.
let private readResponse (read: obj -> 'a) (responseText: string) : Result<'a, string> =
    try
        let response = parse responseText

        if isText response?error then
            Error response?error
        else
            Ok(read response)
    with error ->
        Error("the hotspots module returned an unreadable response: " + string<exn> error)

/// The arguments to give `git`, from the module's answer.
let argumentsFromResponse (responseText: string) : Result<GitArguments, string> =
    let texts (value: obj) =
        items value |> Array.map string<obj> |> Array.toList

    responseText
    |> readResponse (fun response ->
        {
            Window = texts response?windowArguments
            Log = texts response?arguments
        })

/// Whether the module accepts the window, with its reason when it does not.
let windowFromResponse (responseText: string) : Result<unit, string> = readResponse ignore responseText

/// The paths of the files worth analyzing, from the workspace folder, written with `/`.
let candidatesFromResponse (responseText: string) : Result<Set<string>, string> =
    responseText
    |> readResponse (fun response -> items response?files |> Array.map string<obj> |> Set.ofArray)

/// One hotspot of the module's report.
let private hotspotOf (item: obj) : Hotspot =
    {
        FilePath = item?filePath
        Commits = item?commits
        LinesChanged = item?linesChanged
        Score = item?score
        Weight = item?hotspot
        TopFinding =
            {
                Type = item?topFinding?``type``
                Severity = item?topFinding?severity
            }
    }

/// The ranking, from the module's answer.
let rankFromResponse (responseText: string) : Result<HotspotReport, string> =
    responseText
    |> readResponse (fun response ->
        let report = response?report

        if isNull report then
            failwith "the module returned neither a report nor an error"

        {
            Since = report?since
            MinCommits = report?minCommits
            CommitsRead = report?commitsScanned
            CommitsSkipped = report?commitsSkipped
            Hotspots = items report?hotspots |> Array.map hotspotOf |> Array.toList
            Skipped = []
            Cover = everything
        })

/// Ask the module which `git` commands to run.
let askArguments (loaded: LoadedLanguage) (since: string) : Result<GitArguments, string> =
    requestHistory loaded (argumentsRequest since)
    |> Result.bind argumentsFromResponse

/// Ask the module whether `git` read the window as a point in history.
let askWindow (loaded: LoadedLanguage) (input: WindowCheck) : Result<unit, string> =
    requestHistory loaded (windowRequest input) |> Result.bind windowFromResponse

/// Ask the module which files are worth analyzing.
let askCandidates (loaded: LoadedLanguage) (input: RankInput) : Result<Set<string>, string> =
    requestHistory loaded (candidatesRequest input)
    |> Result.bind candidatesFromResponse

/// Ask the module to rank the scanned files.
let askRanking (loaded: LoadedLanguage) (input: RankInput) : Result<HotspotReport, string> =
    requestHistory loaded (rankRequest input) |> Result.bind rankFromResponse
