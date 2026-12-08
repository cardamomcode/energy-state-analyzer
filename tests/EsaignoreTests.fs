// # EsaignoreTests
//
// This suite exercises `.esaignore` pattern matching; each case states whether a path under the project
// root is excluded, read from `parity/ignore-cases.json`, which the command line's matcher answers too. Tests are
// registered by Main.fs. Matching is pure path arithmetic, so cases use
// synthetic absolute paths rather than files on disk.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.EsaignoreTests

open Scriptorium.Quill
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test
open Fable.Core
open Fable.Core.JsInterop
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.Esaignore

/// Root used by every case; paths below it stand in for scanned files.
let private root = "/project"

/// Report whether `relative`, resolved under the synthetic root, is excluded by the given patterns.
let private ignored (patterns: string list) (relative: string) =
    isIgnored (Path(root + "/" + relative)) (Path root) patterns

/// One entry of `parity/ignore-cases.json` that states whether a path is excluded by its patterns.
[<Global>]
type private MatchCase =
    abstract name: string
    abstract patterns: string[]
    abstract path: string
    abstract ignored: bool

/// One entry of `parity/ignore-cases.json` that states what ignore-file text reads as: `patterns`, or
/// `problems` when a line can never exclude a file.
[<Global>]
type private ParseCase =
    abstract name: string
    abstract text: string
    abstract patterns: string[]
    abstract problems: string[]

/// The cases the command line's matcher (`crates/esa-core/src/ignore.rs`) answers too, so the two cannot
/// drift. Includes the leading-star and repeated-suffix cases the earlier position-tracking matcher got
/// wrong.
///
/// invariant: the tests run from the repository root, where `cwd ()` finds the file.
let private sharedCases: obj =
    Fable.Core.JS.JSON.parse (readFileSync (Path(cwd () + "/parity/ignore-cases.json")) (Encoding "utf8"))

let private matchCases: MatchCase list = sharedCases?``match`` |> Array.toList
let private parseCases: ParseCase list = sharedCases?parse |> Array.toList

/// Run every shared case: each pattern case and each way of reading ignore-file text.
let tests =
    testList (
        "Unit: esaignore patterns",
        (matchCases
         |> List.map (fun case ->
             test (
                 case.name,
                 fun _ -> assertThat (ignored (Array.toList case.patterns) case.path) (isEqualTo case.ignored)
             )))
        @ (parseCases
           |> List.map (fun case ->
               test (
                   case.name,
                   fun _ ->
                       let expected =
                           if emitJsExpr case.problems "$0 === undefined" then
                               Ok(Array.toList case.patterns)
                           else
                               Error(Array.toList case.problems)

                       assertThat (parseIgnorePatterns case.text) (isEqualTo expected)
               )))
    )
