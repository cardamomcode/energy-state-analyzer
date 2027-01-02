// # NodeInterop
//
// Callers that need typed failures use this boundary around throwing Node operations: reading a file and
// parsing JSON return their result or an error message, and JSON must also have an object as its root.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.NodeInterop

open Fable.Core
open Energy.Core.FsPath
open Energy.Core.Paths

/// Report whether parsed JSON has the object shape expected by project configuration.
[<Emit("$0 !== null && typeof $0 === 'object' && !Array.isArray($0)")>]
let private isJsonObject (value: obj) : bool = nativeOnly

/// Parses JSON text, erased to the native JSON.parse binding.
///
/// decision: JSON.parse has no F#-side signature to coerce into, so this binding is erased to it, and
/// `jsonParseResult` turns its failures into data.
[<Emit("JSON.parse($0)")>]
let private jsonParse (text: string) : obj = nativeOnly

/// Read a file synchronously with the requested encoding, converting filesystem exceptions into an Error
/// message.
let readFileSyncSafe (path: Path) (encoding: Encoding) : Result<string, string> =
    try
        Ok(readFileSync path encoding)
    with error ->
        Error(string<exn> error)

/// Parse a JSON object, retaining a syntax or shape error for the caller.
let jsonParseResult (text: string) : Result<obj, string> =
    try
        let parsed = jsonParse text

        if not (isJsonObject parsed) then
            Error "Expected a JSON object"
        else
            Ok parsed
    with error ->
        Error(string<exn> error)
