// # CliRuntime
//
// The CLI runtime resolves languages, caches successful parsers by adapter ID, reads UTF-8 source, and
// delegates tree lifetime to Core/ParsedAnalysis.fs. Multi-file analysis is sequential and preserves input
// order. It stops on the first error without returning a partial report; failed grammar loads are not
// cached.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.CliRuntime

open System.Collections.Generic
open System.Threading.Tasks

open Energy.CliNode
open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.LanguageAdapter
open Energy.Core.Report
open Energy.Core.TreeSitter
open Energy.Languages.Registry

/// Parser instances are cached by adapter so every scan/diff invocation pays each grammar's WASM
/// load at most once while preserving deterministic sequential report ordering.

let private parserCache = Dictionary<string, Parser>()

/// Resolve an adapter's grammar asset relative to the package root above the CLI bundle directory.
let private grammarPath relative =
    joinPath (joinPath bundleDirectory (Path "..")) (Path relative)

/// Initialize and load a grammar into a parser, mapping failures to GrammarLoadFailed.
///
/// decision: contains only the tree-sitter boundary whose exceptions have a user-actionable
/// GrammarLoadFailed representation; cache mutation remains outside so programming failures surface.
let private createParser (adapter: LanguageAdapter) : Task<Result<Parser, AnalysisError>> =
    task {
        try
            do! init ()
            let! grammar = load languageCtor (grammarPath adapter.GrammarPath)
            let parser = makeParser parserCtor
            setLanguage parser grammar |> ignore
            return Ok parser
        with error ->
            return Error(GrammarLoadFailed(adapter.Id, string<exn> error))
    }

/// Return the parser cached by adapter ID, or initialize and load one. Only successful loads enter the
/// cache, so a later call can retry a failed load; callers analyze sequentially.
let loadParser (adapter: LanguageAdapter) : Task<Result<Parser, AnalysisError>> =
    task {
        match parserCache.TryGetValue adapter.Id with
        | true, parser -> return Ok parser
        | false, _ ->
            let! parserResult = createParser adapter

            match parserResult with
            | Error error -> return Error error
            | Ok parser ->
                parserCache.Add(adapter.Id, parser)
                return Ok parser
    }

/// Resolve, parse, and analyze one file's source as a task returning its violations.
///
/// decision: `filePath` is a Core.Paths.Path destructured to its backing string, while
/// `sourceText` stays a raw string (it feeds AnalysisInput.Source) — the distinct types remove
/// the swap risk the string/string pair had.
///
/// decision: the analysis knows the file by its path from the working directory, the path the
/// report shows, and not by its absolute path. Rules that read the path, such as the test-file
/// check, then give the same answer wherever the project is checked out: a checkout under
/// `~/tests/` is not a tree of test files.
/// invariant: a failure still names the file as the caller gave it.
let analyzeFile (Path filePath) (sourceText: string) (thresholds: Energy.Core.Analyze.AnalyzeThresholds) =
    task {
        match resolveLanguageForFile filePath with
        | None -> return Error(UnsupportedLanguage filePath)
        | Some adapter ->
            let! parserResult = loadParser adapter
            let reportedPath = relativePath (Path(cwd ())) (Path filePath)

            return
                parserResult
                |> Result.bind (fun parser ->
                    Energy.Core.ParsedAnalysis.analyzeParsedSource
                        parser
                        adapter
                        (Path reportedPath)
                        sourceText
                        thresholds
                    |> Result.map _.Violations
                    |> Result.mapError (function
                        | ParseFailed(_, message) -> ParseFailed(filePath, message)
                        | AnalysisFailed(_, message) -> AnalysisFailed(filePath, message)
                        | other -> other))
    }

/// Read source safely so missing or unreadable files produce a typed boundary error.
let private readSource (filePath: Path) : Result<string, AnalysisError> =
    // decision: use the safe Node binding so a missing/unreadable file becomes an Error payload
    // instead of a thrown exception — no try/with here for the error-shadowing detector to flag.
    match Energy.Core.NodeInterop.readFileSyncSafe filePath (Encoding "utf8") with
    | Ok sourceText -> Ok sourceText
    | Error message ->
        // decision: the error payload is the string edge of this module — unwrap once here for the
        // message rather than threading a Path through AnalysisError.
        let (Path file) = filePath
        Error(SourceReadFailed(file, message))

/// Read a file as UTF-8 and analyze its contents with the supplied thresholds. Read failures become
/// SourceReadFailed; no findings are returned on failure.
let analyzePath (filePath: Path) (thresholds: Energy.Core.Analyze.AnalyzeThresholds) =
    task {
        match readSource filePath with
        | Error error -> return Error error
        | Ok sourceText -> return! analyzeFile filePath sourceText thresholds
    }

/// Analyze a list of files sequentially, preserving source order in the report rows.
///
/// decision: analyzes files sequentially — grammar loads are cached and report rows retain source
/// order without relying on Fable Task.WhenAll support.
let rec analyzeFiles (files: Path list) (thresholds: Energy.Core.Analyze.AnalyzeThresholds) =
    task {
        match files with
        | [] -> return Ok []
        | file :: rest ->
            let! analysis = analyzePath file thresholds

            match analysis with
            | Error error -> return Error error
            | Ok violations ->
                let! remaining = analyzeFiles rest thresholds

                return
                    remaining
                    |> Result.map (fun results ->
                        {
                            FilePath = relativePath (Path(cwd ())) file
                            Violations = violations
                        }
                        :: results)
    }
