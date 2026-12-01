// # MagicStringTests
//
// This suite exercises decision-string counting and exemptions scenarios; each case describes the positive
// result, exemption, boundary, or failure contract it protects. Tests are registered by Main.fs. Shared
// parsing and fixture assertions live in TestUtils.fs, while named case descriptions below state the
// protected outcomes.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.MagicStringTests

open Scriptorium.Quill
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Violation
open Energy.Core.Analyze
open Energy.Core.Detectors.MagicString
open Energy.Core.Position
open Energy.Languages
open Energy.Tests.TestUtils

// decision: exercises the registered pipeline over shared fixtures, proving the adapter hooks
// recognize decision-point strings consistently in every supported grammar.
/// Run the named decision-string counting and exemptions scenarios below; each case describes the positive
/// result, exemption, boundary, or failure contract it protects.
let tests =
    let cases =
        [
            "Python", Python.pythonLanguageAdapter, "python/magic_string.py"
            "TypeScript", TypeScript.typeScriptLanguageAdapter, "typescript/magicString.ts"
            "F#", FSharp.fSharpLanguageAdapter, "fsharp/MagicString.fs"
            "Kotlin", Kotlin.kotlinLanguageAdapter, "kotlin/MagicString.kt"
            "C++", CPlusPlus.cPlusPlusLanguageAdapter, "cpp/magic_string.cpp"
        ]

    let fixtureTests =
        cases
        |> List.map (fun (label, language, fixture) ->
            testAsync (
                (sprintf "%s: repeated comparisons produce one grouped finding" label),
                (fun _ ->
                    toAsync (
                        task {
                            let! (sourceCode, tree) = parseFixture language fixture
                            let violations = analyzeFixture sourceCode tree language fixture
                            assertValidPositions violations sourceCode
                            let clean = findFunctionRange sourceCode (FunctionName "cleanValues")
                            let strings = findFunctionRange sourceCode (FunctionName "flaggedMagicString")

                            assertThat
                                (violationsIn violations clean
                                 |> List.filter (fun v -> v.Type = Magic)
                                 |> List.length)
                                (isEqualTo 0)

                            let hits = violationsIn violations strings |> List.filter (fun v -> v.Type = Magic)
                            assertThat hits.Length (isEqualTo 1)
                            assertThat (List.head hits).Message (satisfy (fun message -> message.Contains("pending")))
                        }
                    ))
            ))

    testList (
        "Integration: magic strings (real code examples)",
        fixtureTests
        @ [
            testAsync (
                "Rust: test files and directories exempt magic strings",
                (fun _ ->
                    toAsync (
                        task {
                            let! (sourceCode, tree) = parseFixture Rust.rustLanguageAdapter "rust/adapter.rs"
                            let flagged = findFunctionRange sourceCode (FunctionName "flagged_string")

                            /// Analyze the fixture with the supplied filename and string options, then
                            /// count magic findings.
                            let count fileName options =
                                {
                                    Source = sourceCode
                                    Tree = tree
                                    Language = Rust.rustLanguageAdapter
                                    FileName = fileName
                                }
                                |> analyzeWith options
                                |> _.Violations
                                |> fun violations -> violationsIn violations flagged
                                |> List.filter (fun violation ->
                                    violation.Message.StartsWith("Magic string:", System.StringComparison.Ordinal))
                                |> List.length

                            assertThat (count "src/pricing.rs" defaultThresholds) (isEqualTo 1)
                            assertThat (count "src/latest_pricing.rs" defaultThresholds) (isEqualTo 1)

                            for fileName in
                                [
                                    "tests/pricing.rs"
                                    "src/test/pricing.rs"
                                    "src/pricing_test.rs"
                                    "src/pricing_tests.rs"
                                    "src/tests.rs"
                                ] do
                                assertThat (count fileName defaultThresholds) (isEqualTo 0)

                            let includeTests =
                                { defaultThresholds with
                                    MagicString =
                                        { defaultThresholds.MagicString with
                                            IncludeTestFiles = true
                                        }
                                }

                            assertThat (count "src/pricing_tests.rs" includeTests) (isEqualTo 1)
                        }
                    ))
            )
            testAsync (
                "Python membership strings and repeated dictionary keys are grouped",
                (fun _ ->
                    toAsync (
                        task {
                            let! (sourceCode, tree) =
                                parseFixture Python.pythonLanguageAdapter "python/magic_string.py"

                            let violations =
                                analyzeFixture sourceCode tree Python.pythonLanguageAdapter "magic_string.py"

                            let membership = findFunctionRange sourceCode (FunctionName "flaggedMembership")
                            let dictKey = findFunctionRange sourceCode (FunctionName "flaggedDictKey")

                            let membershipHits =
                                violationsIn violations membership |> List.filter (fun v -> v.Type = Magic)

                            let keyHits =
                                violationsIn violations dictKey |> List.filter (fun v -> v.Type = Magic)

                            assertThat membershipHits.Length (isEqualTo 1)

                            assertThat
                                (List.head membershipHits).Message
                                (satisfy (fun message -> message.Contains("queued")))

                            assertThat keyHits.Length (isEqualTo 1)
                        }
                    ))
            )
            testAsync (
                "options and interpolated keys retain their exemptions",
                (fun _ ->
                    toAsync (
                        task {
                            let! (sourceCode, tree) =
                                parseFixture Python.pythonLanguageAdapter "python/magic_string.py"

                            let positions = createPositionLookup sourceCode
                            let clean = findFunctionRange sourceCode (FunctionName "cleanValues")
                            let strings = findFunctionRange sourceCode (FunctionName "flaggedMagicString")

                            let disabled =
                                createTestContext
                                    sourceCode
                                    tree
                                    Python.pythonLanguageAdapter
                                    "magic_string.py"
                                    { defaultThresholds with
                                        MagicString =
                                            {
                                                Enabled = false
                                                MinDuplicates = 2
                                                Allowlist = []
                                                IncludeTestFiles = false
                                            }
                                    }
                                |> Energy.Core.DetectorPipeline.detectorPipeline
                                |> _.Violations

                            let singleUse =
                                createTestContext
                                    sourceCode
                                    tree
                                    Python.pythonLanguageAdapter
                                    "magic_string.py"
                                    { defaultThresholds with
                                        MagicString =
                                            {
                                                Enabled = true
                                                MinDuplicates = 1
                                                Allowlist = [ ""; "utf-8"; "__main__" ]
                                                IncludeTestFiles = false
                                            }
                                    }
                                |> analyzeMagicStrings
                                |> _.Violations

                            let customAllowlist =
                                createTestContext
                                    sourceCode
                                    tree
                                    Python.pythonLanguageAdapter
                                    "magic_string.py"
                                    { defaultThresholds with
                                        MagicString =
                                            {
                                                Enabled = true
                                                MinDuplicates = 2
                                                Allowlist = [ ""; "utf-8"; "__main__"; "pending" ]
                                                IncludeTestFiles = false
                                            }
                                    }
                                |> analyzeMagicStrings
                                |> _.Violations

                            // The pipeline, not the detector, honors the enabled option; the other magic detector stays on.
                            assertThat
                                (disabled
                                 |> List.filter (fun v ->
                                     v.Type = Magic
                                     && v.Message.StartsWith("Magic string", System.StringComparison.Ordinal))
                                 |> List.length)
                                (isEqualTo 0)

                            assertThat
                                (violationsIn singleUse clean
                                 |> List.filter (fun v -> v.Type = Magic)
                                 |> List.length
                                    >
                                    0)
                                isTrue

                            assertThat
                                (violationsIn customAllowlist strings
                                 |> List.filter (fun v -> v.Type = Magic)
                                 |> List.length)
                                (isEqualTo 0)
                        }
                    ))
            )
            testAsync (
                "test files are exempt unless includeTestFiles is set",
                (fun _ ->
                    toAsync (
                        task {
                            let! (sourceCode, tree) =
                                parseFixture Python.pythonLanguageAdapter "python/magic_string.py"

                            let positions = createPositionLookup sourceCode
                            let strings = findFunctionRange sourceCode (FunctionName "flaggedMagicString")

                            let testFileExempt =
                                createTestContext
                                    sourceCode
                                    tree
                                    Python.pythonLanguageAdapter
                                    "src/test/magicString.py"
                                    { defaultThresholds with
                                        MagicString =
                                            {
                                                Enabled = true
                                                MinDuplicates = 2
                                                Allowlist = [ ""; "utf-8"; "__main__" ]
                                                IncludeTestFiles = false
                                            }
                                    }
                                |> analyzeMagicStrings
                                |> _.Violations

                            let testFileIncluded =
                                createTestContext
                                    sourceCode
                                    tree
                                    Python.pythonLanguageAdapter
                                    "src/test/magicString.py"
                                    { defaultThresholds with
                                        MagicString =
                                            {
                                                Enabled = true
                                                MinDuplicates = 2
                                                Allowlist = [ ""; "utf-8"; "__main__" ]
                                                IncludeTestFiles = true
                                            }
                                    }
                                |> analyzeMagicStrings
                                |> _.Violations

                            assertThat
                                (violationsIn testFileExempt strings
                                 |> List.filter (fun v -> v.Type = Magic)
                                 |> List.length)
                                (isEqualTo 0)

                            assertThat
                                (violationsIn testFileIncluded strings
                                 |> List.filter (fun v -> v.Type = Magic)
                                 |> List.length)
                                (isEqualTo 1)
                        }
                    ))
            )
        ]
    )
