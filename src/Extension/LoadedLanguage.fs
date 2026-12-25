// # LoadedLanguage
//
// One analysis module: the Rust analysis core and one language's grammar, compiled to WebAssembly
// (crates/esa-wasm). A module is loaded the first time a document of its language is analyzed. Text
// crosses into the module as a JSON request and back as a JSON response; ModuleReport.fs reads the
// response.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.LoadedLanguage

open System.Threading.Tasks

open Fable.Core

open Energy.Core.Paths

/// An analysis module ready to answer requests.
///
/// invariant: `Instance` is always usable. A request that traps leaves an instance's memory in an unknown
/// state, so the instance is replaced by a fresh one before the failure is reported.
type LoadedLanguage =
    {
        /// The module's name: the language it holds, as in `modules/esa-<name>.wasm`.
        ModuleName: string
        /// The compiled module, kept so a fresh instance needs no second read or compile.
        Compiled: obj
        mutable Instance: obj
    }

[<Import("readFile", "node:fs/promises")>]
let private readFile (path: Path) : Task<obj> = nativeOnly

[<Emit("WebAssembly.compile($0)")>]
let private compile (bytes: obj) : Task<obj> = nativeOnly

/// A module imports nothing from its host, so it is instantiated with no imports.
[<Emit("new WebAssembly.Instance($0, {}).exports")>]
let private instantiate (compiled: obj) : obj = nativeOnly

/// The name of an export of a module, erased to its text so that `exchange` cannot be given it in place of
/// the request.
[<Erase>]
type private ExportName = ExportName of string

/// Copy the request into the module's memory, call the named export, and copy the response out, releasing
/// both buffers. The memory rules are documented in crates/esa-wasm/src/abi.rs.
///
/// decision: the memory view is created after each call into the module, never held across one, because
/// a call can grow the memory and detach every earlier view.
[<Emit("""(() => {
    const wasm = $0;
    const request = new TextEncoder().encode($1);
    const requestAddress = wasm.esa_alloc(request.length);
    new Uint8Array(wasm.memory.buffer, requestAddress, request.length).set(request);
    const packed = wasm[$2](requestAddress, request.length);
    wasm.esa_free(requestAddress, request.length);
    const address = Number(packed >> 32n);
    const length = Number(packed & 0xffffffffn);
    const response = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, address, length));
    wasm.esa_free(address, length);
    return response;
})()""")>]
let private exchange (instance: obj) (request: string) (entry: ExportName) : string = nativeOnly

/// Read and compile the module at a path. A missing or invalid file fails the task.
let loadModule (moduleName: string) (path: Path) : Task<LoadedLanguage> =
    task {
        let! bytes = readFile path
        let! compiled = compile bytes

        return
            {
                ModuleName = moduleName
                Compiled = compiled
                Instance = instantiate compiled
            }
    }

/// The export of a module that a request goes to.
type private Export =
    | Analysis
    | History
    | Comparison

/// The name a module exports a request's entry point by.
let private exportName (export: Export) : ExportName =
    match export with
    | Analysis -> ExportName "esa_analyze"
    | History -> ExportName "esa_hotspots"
    | Comparison -> ExportName "esa_duplicates"

/// Send one JSON request to an export and return the JSON response, or the message of the failure
/// that stopped the module.
let private requestTo (export: Export) (loaded: LoadedLanguage) (requestText: string) : Result<string, string> =
    try
        Ok(exchange loaded.Instance requestText (exportName export))
    with error ->
        loaded.Instance <- instantiate loaded.Compiled
        Error(string<exn> error)

/// Send one analysis request and return the JSON response, or the message of the failure that stopped the
/// module.
let request (loaded: LoadedLanguage) (requestText: string) : Result<string, string> =
    requestTo Analysis loaded requestText

/// Send one history request to the hotspots module, which has no grammar, and return the JSON response.
let requestHistory (loaded: LoadedLanguage) (requestText: string) : Result<string, string> =
    requestTo History loaded requestText

/// Send one duplicates request to a language's module, which compares the files it is sent with each other,
/// and return the JSON response.
let requestComparison (loaded: LoadedLanguage) (requestText: string) : Result<string, string> =
    requestTo Comparison loaded requestText
