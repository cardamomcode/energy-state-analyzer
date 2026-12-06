// # SupportedFiles
//
// Which files the analyzer handles, by file-name suffix, and the editor language ID of each. It knows
// nothing of grammars or adapters, so hosts that only need to recognize a supported file, such as a
// directory scan, do not load the analyzer to ask.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.SupportedFiles

open System

/// Map a file's trailing suffix to its language id, longest suffix first.
///
/// decision: keep suffixes instead of extracting only the final extension so compound C++ template
/// names such as `config.hpp.in` retain their language identity. Longest-first matching makes this
/// deterministic if future suffixes overlap, while ordinal case-insensitive comparison preserves the
/// CLI's current case-insensitive behavior without locale-dependent filename rules.
let private suffixToLanguageId =
    [
        ".py", "python"
        ".fs", "fsharp"
        ".fsx", "fsharp"
        ".fsi", "fsharp"
        ".ts", "typescript"
        ".tsx", "typescriptreact"
        ".cs", "csharp"
        ".csx", "csharp"
        ".erl", "erlang"
        ".hrl", "erlang"
        ".rs", "rust"
        ".kt", "kotlin"
        ".kts", "kotlin"
        ".cpp", "cpp"
        ".cppm", "cpp"
        ".cc", "cpp"
        ".ccm", "cpp"
        ".cxx", "cpp"
        ".cxxm", "cpp"
        ".c++", "cpp"
        ".c++m", "cpp"
        ".hpp", "cpp"
        ".hh", "cpp"
        ".hxx", "cpp"
        ".h++", "cpp"
        ".h", "cpp"
        ".ii", "cpp"
        ".ino", "cpp"
        ".inl", "cpp"
        ".ipp", "cpp"
        ".ixx", "cpp"
        ".mpp", "cpp"
        ".mxx", "cpp"
        ".tpp", "cpp"
        ".txx", "cpp"
        ".hpp.in", "cpp"
        ".h.in", "cpp"
    ]
    |> List.sortByDescending (fun (suffix, _) -> suffix.Length)

/// Resolve the longest recognized filename suffix using ordinal case-insensitive comparison, then return
/// its editor language ID; unsupported names return None.
let languageIdForFile (fileName: string) : string option =
    suffixToLanguageId
    |> List.tryFind (fun (suffix, _) -> fileName.EndsWith(suffix, StringComparison.OrdinalIgnoreCase))
    |> Option.map snd
