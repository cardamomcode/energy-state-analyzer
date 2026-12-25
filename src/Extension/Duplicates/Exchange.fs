// # Exchange
//
// Asks a language's module (crates/esa-wasm/src/duplicates.rs) the request of Requests.fs and reads its
// answer into their types, passing the module's own error on. It knows nothing of the editor, so it is
// tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Duplicates.Exchange

open Fable.Core
open Fable.Core.JsInterop

open Energy.Extension.Duplicates.Requests
open Energy.Extension.LoadedLanguage
open Energy.Extension.WorkspaceAnalysis

[<Emit("JSON.parse($0)")>]
let private parse (text: string) : obj = nativeOnly

[<Emit("typeof $0 === 'string'")>]
let private isText (value: obj) : bool = nativeOnly

[<Emit("Array.isArray($0) ? $0 : []")>]
let private items (value: obj) : obj array = nativeOnly

let private copyOf (item: obj) : Copy =
    {
        FilePath = item?filePath
        StartLine = item?startLine
        EndLine = item?endLine
    }

let private groupOf (item: obj) : DuplicateGroup =
    {
        Tokens = item?tokens
        RepeatedTokens = item?repeatedTokens
        Copies = items item?copies |> Array.map copyOf |> Array.toList
        Differences =
            items item?differences
            |> Array.map (fun values -> items values |> Array.map string<obj> |> Array.toList)
            |> Array.toList
    }

let private skippedOf (item: obj) : SkippedFile =
    {
        FileName = item?fileName
        Reason = item?reason
    }

/// The comparison, from the module's answer: its report and the files it skipped, or its own error.
let comparisonFromResponse (responseText: string) : Result<Comparison, string> =
    try
        let response = parse responseText
        let report = response?report

        if isText response?error then
            Error response?error
        elif isNull report then
            Error "the module returned neither a report nor an error"
        else
            Ok
                {
                    MinTokens = report?minTokens
                    MinCopies = report?minCopies
                    FilesCompared = report?filesCompared
                    GroupsFound = report?groupsFound
                    Groups = items report?groups |> Array.map groupOf |> Array.toList
                    Skipped = items response?skipped |> Array.map skippedOf |> Array.toList
                    Waited = 0.0
                }
    with error ->
        Error("the module returned an unreadable response: " + string<exn> error)

/// Ask a language's module to compare its files with each other.
let askComparison
    (loaded: LoadedLanguage)
    (settings: DuplicateSettings)
    (files: SentFile list)
    : Result<Comparison, string> =
    requestComparison loaded (compareRequest settings files)
    |> Result.bind comparisonFromResponse
