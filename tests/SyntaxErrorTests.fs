// # SyntaxErrorTests
//
// A file the parser could not read completely must never produce the same report as a clean file. These
// cases run the complete pipeline over inline sources in every supported language and pin the single
// syntax-error finding: its presence on damaged input, its absence on valid input, its location, and its
// suppression.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.SyntaxErrorTests

open Scriptorium.Quill
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Analyze
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.TreeSitter
open Energy.Core.Violation
open Energy.Languages.Registry

/// One language's inline inputs: source the grammar accepts and source it cannot read completely.
type private LanguageCase =
    {
        LanguageId: string
        FileName: string
        Valid: string
        Broken: string
    }

let private languageCases =
    [
        {
            LanguageId = "python"
            FileName = "sample.py"
            Valid = "def area(width, height):\n    return width * height\n"
            Broken = "def area(width, height:\n    return width *\n"
        }
        {
            LanguageId = "typescript"
            FileName = "sample.ts"
            Valid = "function area(width: number, height: number) { return width * height; }\n"
            Broken = "function area(width: number, height: number { return width * ; }\n"
        }
        {
            LanguageId = "fsharp"
            FileName = "Sample.fs"
            Valid = "module Sample\n\nlet area width height = width * height\n"
            Broken = "module Sample\n\nlet area width height = (width *\n"
        }
        {
            LanguageId = "csharp"
            FileName = "Sample.cs"
            Valid = "class Sample { int Area(int width, int height) { return width * height; } }\n"
            Broken = "class Sample { int Area(int width, int height { return width * ; } }\n"
        }
        {
            LanguageId = "kotlin"
            FileName = "Sample.kt"
            Valid = "fun area(width: Int, height: Int): Int = width * height\n"
            Broken = "fun area(width: Int, height: Int: Int = width * \n"
        }
        {
            LanguageId = "rust"
            FileName = "sample.rs"
            Valid = "fn area(width: i32, height: i32) -> i32 { width * height }\n"
            Broken = "fn area(width: i32, height: i32 -> i32 { width * }\n"
        }
        {
            LanguageId = "cpp"
            FileName = "sample.cpp"
            Valid = "int area(int width, int height) { return width * height; }\n"
            Broken = "int area(int width, int height { return width * ; }\n"
        }
        {
            LanguageId = "erlang"
            FileName = "sample.erl"
            Valid = "-module(sample).\n\narea(Width, Height) -> Width * Height.\n"
            Broken = "-module(sample).\n\narea(Width, Height -> Width * .\n"
        }
    ]

let private pythonCase =
    languageCases |> List.find (fun case -> case.LanguageId = "python")

/// Parse inline source with the language's bundled grammar and return every finding of the full pipeline.
let private analyzeInline (case: LanguageCase) (source: string) =
    task {
        let language = languages.[case.LanguageId]
        let! tree = parseWith (Path(cwd () + "/" + language.GrammarPath)) source

        return
            analyze
                {
                    Source = source
                    Tree = tree
                    Language = language
                    FileName = case.FileName
                }
            |> _.Violations
    }

let private syntaxErrors (violations: EnergyViolation list) =
    violations |> List.filter (fun violation -> violation.Type = SyntaxError)

let private brokenSourceTest (case: LanguageCase) =
    testAsync (
        case.LanguageId
        + ": a file the parser cannot read completely reports one low syntax-error finding",
        fun _ ->
            toAsync (
                task {
                    let! violations = analyzeInline case case.Broken
                    let findings = syntaxErrors violations
                    assertThat findings.Length (isEqualTo 1)
                    assertThat findings.Head.Severity (isEqualTo Low)
                }
            )
    )

let private validSourceTest (case: LanguageCase) =
    testAsync (
        case.LanguageId + ": valid source reports no syntax-error finding",
        fun _ ->
            toAsync (
                task {
                    let! violations = analyzeInline case case.Valid
                    assertThat (syntaxErrors violations) isEmpty
                }
            )
    )

let tests =
    testList (
        "Syntax errors",
        (languageCases |> List.map brokenSourceTest)
        @ (languageCases |> List.map validSourceTest)
        @ [
            testAsync (
                "the finding leads the report and points at the first damaged line",
                fun _ ->
                    toAsync (
                        task {
                            let source = "total = 1\n\ndef area(width, height:\n    return width * height\n"
                            let! violations = analyzeInline pythonCase source
                            assertThat violations.Head.Type (isEqualTo SyntaxError)
                            assertThat violations.Head.Line (isEqualTo 2)
                        }
                    )
            )
            testAsync (
                "a file-scoped esa-ignore for syntax-error silences the finding without a stale-directive note",
                fun _ ->
                    toAsync (
                        task {
                            let source =
                                "# grammar gap, compiles fine\n# esa-ignore-file: syntax-error\ndef area(width, height:\n    return 1\n"

                            let! violations = analyzeInline pythonCase source
                            assertThat violations isEmpty
                        }
                    )
            )
        ]
    )
