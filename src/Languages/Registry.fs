// # Registry
//
// Hosts share this registry of supported language adapters. Editor IDs select adapters directly; CLI
// filenames use longest-first, case-insensitive suffix matching, including compound C++ suffixes.
// Unsupported input returns None so hosts can choose skip or error behavior. Each adapter implements
// ../Core/LanguageAdapter.fs.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.Registry

open Energy.Core.LanguageAdapter
open Energy.Core.SupportedFiles

/// Register every supported language adapter, keyed by VS Code language id.
///
/// decision: the registry is keyed by VS Code language id; the extension receives that canonical
/// identifier directly, while the CLI resolves an extension through the same registry below.
let languages: Map<string, LanguageAdapter> =
    [
        "python", Python.pythonLanguageAdapter
        "fsharp", FSharp.fSharpLanguageAdapter
        "typescript", TypeScript.typeScriptLanguageAdapter
        "typescriptreact", TypeScript.tsxLanguageAdapter
        "kotlin", Kotlin.kotlinLanguageAdapter
        "cpp", CPlusPlus.cPlusPlusLanguageAdapter
        "csharp", CSharp.cSharpLanguageAdapter
        "erlang", Erlang.erlangLanguageAdapter
        "rust", Rust.rustLanguageAdapter
    ]
    |> Map.ofList

/// Look up an adapter by exact editor language ID, returning None for unsupported IDs.
let tryFind languageId = Map.tryFind languageId languages

/// Resolve a file name to the adapter of its language; unsupported names return None. The suffix rules
/// are in Core/SupportedFiles.fs.
let resolveLanguageForFile (fileName: string) =
    languageIdForFile fileName |> Option.bind tryFind
