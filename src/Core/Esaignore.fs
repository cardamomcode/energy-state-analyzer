// # Esaignore
//
// Root-local ignore patterns control which files hosts include. Blank and hash-comment lines are
// discarded; literal paths and basename star patterns use the small matcher below rather than full
// gitignore semantics. A line in a form the matcher does not read is an error, with the same wording
// as the command line (`crates/esa-core/src/ignore.rs`), so one file is read the same way by both. Both
// matchers answer the cases in `parity/ignore-cases.json`, and a test on each side reads that file, so a
// change to one without the other fails. Matching is case-sensitive, as `.gitignore` is on Linux and macOS.
// Scan.fs and the editor Analysis.fs consume the same rules, with an explicit editor fixture override at
// its boundary.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Esaignore

open Fable.Core
open Energy.Core.FsPath
open Energy.Core.Paths

/// A `.esaignore` pattern: a literal path or a single-segment basename glob.
///
/// decision: typed rather than left as a raw string so a pattern cannot be transposed with
/// the path it is matched against.
[<Erase>]
type IgnorePattern = IgnorePattern of string

/// Root-local filename containing scan and editor exclusion patterns.
let esaignoreFileName = ".esaignore"

/// The forms this matcher does not read, each with what to say about it. The first that a pattern has
/// is the one reported.
///
/// decision: such a line is an error and not a pattern that matches nothing. It is written to exclude
/// something, and a host that reads on would analyze what it was meant to leave out without saying so.
/// Each is a form a `.gitignore` reads and this matcher does not.
/// invariant: the forms, their order, and their wording are those of `crates/esa-core/src/ignore.rs`;
/// `parity/ignore-cases.json` pins them.
let private unreadableForms: ((string -> bool) * string) list =
    [
        (fun pattern -> pattern.StartsWith("!", System.StringComparison.Ordinal)), "a pattern cannot be negated with !"
        (fun pattern ->
            pattern.StartsWith("/", System.StringComparison.Ordinal)
            || pattern.StartsWith("./", System.StringComparison.Ordinal)),
        "a pattern is a path from this file's directory and starts with neither / nor ./"
        (fun pattern -> pattern.Contains " #"), "a comment has a line of its own"
        (fun pattern -> pattern.Contains "\\"), "a pattern separates directories with /"
        (fun pattern -> pattern.Contains "*" && pattern.Contains "/"),
        "a pattern with * names one file or directory and holds no /"
    ]

/// Why a line can never exclude a file, or None when it is a pattern this matcher reads.
let private problemWith (pattern: string) =
    unreadableForms
    |> List.tryFind (fun (hasForm, _) -> hasForm pattern)
    |> Option.map snd

/// The patterns of ignore-file text: one per line, without blank lines, `#` comment lines, or trailing
/// slashes. Otherwise every line that can never exclude a file, each with its number and the reason.
let parseIgnorePatterns (text: string) : Result<string list, string list> =
    let lines =
        text.Split('\n')
        |> Array.toList
        |> List.mapi (fun index line -> index + 1, line.Trim())
        |> List.filter (fun (_, line) -> line <> "" && not (line.StartsWith("#", System.StringComparison.Ordinal)))
        |> List.map (fun (number, line) -> number, line.TrimEnd('/'))

    let problems =
        lines
        |> List.choose (fun (number, pattern) ->
            problemWith pattern
            |> Option.map (fun problem -> "line " + string<int> number + ": " + problem + ": " + pattern))

    if problems.IsEmpty then
        Ok(lines |> List.map snd)
    else
        Error problems

/// Read `.esaignore` patterns from the project root into a list; none when the file does not exist.
///
/// decision: deliberately supports only literal paths and single-segment basename globs; matching
/// scan's intentionally small glob surface avoids silently claiming full gitignore semantics.
/// invariant: a file that holds a line that can never exclude a file is an error that names the file.
let loadIgnorePatterns (rootDir: string) : Result<string list, string> =
    let ignorePath = joinPath (Path rootDir) (Path esaignoreFileName)

    if not (existsSync ignorePath) then
        Ok []
    else
        let (Path shown) = ignorePath

        parseIgnorePatterns (readFileSync ignorePath (Encoding "utf8"))
        |> Result.mapError (fun problems -> "Invalid " + shown + ": " + String.concat "; " problems)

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
