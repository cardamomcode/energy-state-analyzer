// # Grammar
//
// Each activation owns its loaded analysis modules and in-flight load tasks. A module holds the analysis
// core and one language's grammar, and is loaded the first time a document of that language is analyzed.
// Concurrent requests share pending work; success populates the completed cache and failure remains
// retryable once its pending task is removed. Unknown language IDs return a successful absence.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.Grammar

open System.Collections.Generic
open System.Threading.Tasks

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Extension.LoadedLanguage

/// The analysis module for each editor language ID.
///
/// invariant: every language in Languages/Registry.fs has an entry; a test fails when one is missing.
/// decision: TypeScript and TSX share one module, because their grammars come from one source and the
/// module picks between them by file name.
let moduleNames =
    Map
        [
            "python", "python"
            "fsharp", "fsharp"
            "typescript", "typescript"
            "typescriptreact", "typescript"
            "kotlin", "kotlin"
            "cpp", "cpp"
            "csharp", "csharp"
            "erlang", "erlang"
            "rust", "rust"
        ]

/// Where a module is packaged, relative to the extension's directory.
let modulePath (moduleName: string) =
    Path("modules/esa-" + moduleName + ".wasm")

/// Activation-owned module state: package path, loaded modules, and shared pending load tasks, both keyed
/// by module name. Failed loads leave no completed entry and can be retried.
type GrammarContext =
    {
        ExtensionPath: string
        LoadedLanguages: Dictionary<string, LoadedLanguage>
        InFlightLoads: Dictionary<string, Task<Result<LoadedLanguage, AnalysisError>>>
    }

/// Log the packaged module path being loaded to aid diagnosis of missing WASM assets.
let private logPath (message: string) (path: Path) : unit =
    Fable.Core.JS.console.log (message, path)

/// Log a successful load after the module has entered the cache.
let private logSuccess (message: string) : unit = Fable.Core.JS.console.log (message)

/// Start loading a module and record it in the cache when it arrives.
let private load (moduleName: string) (context: GrammarContext) : Task<Result<LoadedLanguage, AnalysisError>> =
    task {
        try
            let path = joinPath (Path context.ExtensionPath) (modulePath moduleName)
            logPath ("📁 Loading " + moduleName + " analysis module:") path
            let! loaded = loadModule moduleName path
            context.LoadedLanguages.Add(moduleName, loaded)
            logSuccess ("✅ " + moduleName + " analysis module loaded successfully")
            return Ok loaded
        with error ->
            return Error(GrammarLoadFailed(moduleName, string<exn> error))
    }

/// The load of a module that is under way, starting one when there is none.
let private pendingLoad moduleName (context: GrammarContext) =
    let pending =
        match context.InFlightLoads.TryGetValue moduleName with
        | true, existing -> existing
        | false, _ -> load moduleName context

    if not (context.InFlightLoads.ContainsKey moduleName) then
        context.InFlightLoads.Add(moduleName, pending)

    pending

/// Wait for a pending load and forget it once it has finished.
///
/// decision: only the waiter for the current task removes it; a failed load must be retryable on
/// the next event without an older waiter removing a newer retry.
let private awaitLoad moduleName (context: GrammarContext) (pending: Task<Result<LoadedLanguage, AnalysisError>>) =
    task {
        let! loaded = pending

        match context.InFlightLoads.TryGetValue moduleName with
        | true, current when current = pending -> context.InFlightLoads.Remove moduleName |> ignore
        | _ -> ()

        return loaded |> Result.map Some
    }

/// Return the cached module of that name, share an in-flight load, or begin a new one.
let private getOrLoadModule (moduleName: string) (context: GrammarContext) =
    match context.LoadedLanguages.TryGetValue moduleName with
    | true, loaded -> Task.FromResult(Ok loaded)
    | false, _ ->
        task {
            let! loaded = pendingLoad moduleName context |> awaitLoad moduleName context
            return loaded |> Result.map Option.get
        }

/// The module that reads history for the hotspots view. It holds no grammar, so it belongs to no language.
let hotspotsModuleName = "hotspots"

/// Return the hotspots module, loading it the first time it is asked for.
let getOrLoadHotspots (context: GrammarContext) : Task<Result<LoadedLanguage, AnalysisError>> =
    getOrLoadModule hotspotsModuleName context

/// Return the cached module for a language, share an in-flight load, or begin a new one.
///
/// Unknown language IDs produce Ok None. Completed loads enter the completed cache before the pending
/// entry is removed; failures are returned without being cached so a later request can retry.
let getOrLoadLanguage
    (languageId: string)
    (context: GrammarContext)
    : Task<Result<LoadedLanguage option, AnalysisError>> =
    match Map.tryFind languageId moduleNames with
    | None -> Task.FromResult(Ok None)
    | Some moduleName ->
        match context.LoadedLanguages.TryGetValue moduleName with
        | true, loaded -> Task.FromResult(Ok(Some loaded))
        | false, _ -> pendingLoad moduleName context |> awaitLoad moduleName context
