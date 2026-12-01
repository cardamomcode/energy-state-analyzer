// # GrammarCache
//
// Tests load real grammar WASMs, and the largest (F#, 12 MB) takes seconds to instantiate. This module
// keeps one pending load per grammar for the whole test process, and parses inline source against it, so
// no suite pays for a grammar another suite has already requested.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.GrammarCache

open System.Threading.Tasks

open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.TreeSitter

/// Pending grammar loads shared by every test that uses the same grammar WASM.
let private grammarLoads =
    System.Collections.Generic.Dictionary<string, Task<Grammar>>()

/// Load one grammar instance per WASM path, including when tests request it concurrently.
///
/// decision: caches the pending task, not only its result, because Quill starts async cases in
/// parallel and simultaneous cache misses would otherwise instantiate the same WASM repeatedly.
let getOrLoadGrammar (grammarPath: string) : Task<Grammar> =
    match grammarLoads.TryGetValue grammarPath with
    | true, pending -> pending
    | false, _ ->
        let pending =
            task {
                do! init ()
                return! load languageCtor (Path grammarPath)
            }

        grammarLoads.Add(grammarPath, pending)
        pending

/// Parse inline source with the language's shared grammar instance and return the root node.
///
/// decision: inline sources go through the same grammar cache as fixtures. Loading a grammar per call
/// instantiates its WASM again, and the F# grammar then exceeds the 5-second test timeout on CI.
let parseSource (language: Energy.Core.LanguageAdapter.LanguageAdapter) (sourceCode: string) : Task<Node> =
    task {
        let! grammar = getOrLoadGrammar (cwd () + "/" + language.GrammarPath)
        let parser = makeParser parserCtor
        setLanguage parser grammar |> ignore
        return rootNode (parse parser sourceCode)
    }
