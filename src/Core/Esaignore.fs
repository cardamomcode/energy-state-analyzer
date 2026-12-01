// # Esaignore
//
// Root-local ignore patterns control which files hosts include. Blank and hash-comment lines are
// discarded; literal paths and basename star patterns use the small matcher below rather than full
// gitignore semantics. Scan.fs and the editor Analysis.fs consume the same rules, with an explicit editor
// fixture override at its boundary.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Esaignore

open Fable.Core
open Energy.Core.FsPath
open Energy.Core.Paths

/// A `.esaignore` pattern: a literal path or a single-segment basename glob.
///
/// decision: typed rather than left as a raw string so a pattern can no longer be transposed with
/// the path it is matched against.
/// invariant: every `IgnorePattern` value has exactly its wrapped string as its JavaScript
/// representation.
[<Erase>]
type IgnorePattern = IgnorePattern of string

/// Root-local filename containing scan and editor exclusion patterns.
let esaignoreFileName = ".esaignore"

/// Read `.esaignore` patterns from the project root into a list.
///
/// decision: deliberately supports only literal paths and single-segment basename globs; matching
/// scan's intentionally small glob surface avoids silently claiming full gitignore semantics.
let loadIgnorePatterns (rootDir: string) : string list =
    let ignorePath = joinPath (Path rootDir) (Path esaignoreFileName)

    if not (existsSync ignorePath) then
        []
    else
        (readFileSync ignorePath (Encoding "utf8")).Split('\n')
        |> Array.map _.Trim()
        |> Array.filter (fun line -> line <> "" && not (line.StartsWith("#", System.StringComparison.Ordinal)))
        |> Array.map (fun line -> line.TrimEnd('/'))
        |> Array.toList

/// Match a slash-containing pattern against a relative path or its descendants; a single segment matches
/// any complete path segment.
let private matchesLiteralPattern (relative: string) (IgnorePattern pattern) =
    if pattern.Contains "/" then
        relative = pattern
        || relative.StartsWith(pattern + "/", System.StringComparison.Ordinal)
    else
        relative.Split('/') |> Array.contains pattern

/// Match star-separated literal pieces against a basename using ordered, case-sensitive searches. This
/// small matcher is not a gitignore engine; the first piece is a prefix, the last piece is a suffix, and
/// any middle pieces must appear in order between them without overlapping either end.
///
/// decision: the ends are anchored explicitly rather than by tracking a zero position, because an empty
/// leading piece (`*.stories.tsx`) leaves the position at zero and would re-anchor the next piece as a
/// prefix, and a first-occurrence search for the last piece would reject `a.ts.ts` against `*.ts`.
let private matchesBasenameGlob (IgnorePattern pattern) (name: string) =
    let pieces = pattern.Split('*')
    let prefix = pieces[0]
    let suffix = pieces[pieces.Length - 1]
    let suffixStart = name.Length - suffix.Length

    /// Find each middle piece in order, leftmost first, so every piece ends before the suffix begins.
    let rec middleFits (remaining: string list) (position: int) =
        match remaining with
        | [] -> position <= suffixStart
        | part :: rest ->
            let index = name.IndexOf(part, position, System.StringComparison.Ordinal)
            index >= 0 && middleFits rest (index + part.Length)

    name.StartsWith(prefix, System.StringComparison.Ordinal)
    && name.EndsWith(suffix, System.StringComparison.Ordinal)
    && middleFits (pieces[1 .. pieces.Length - 2] |> Array.toList) prefix.Length

/// Report whether an absolute path under rootDir matches any ignore pattern.
///
/// decision: keeps its Path values unwrapped — they flow straight into the fs/path bindings
/// (relativePath/basename) rather than round-tripping through a destructured string.
let isIgnored (absolutePath: Path) (rootDir: Path) (patterns: string list) =
    if patterns.IsEmpty then
        false
    else
        let relative =
            relativePath rootDir absolutePath
            |> fun path -> path.Replace(pathSeparator, "/")

        let name = basename absolutePath

        patterns
        |> List.exists (fun pattern ->
            let typedPattern = IgnorePattern pattern

            if pattern.Contains "*" then
                matchesBasenameGlob typedPattern name
            else
                matchesLiteralPattern relative typedPattern)
