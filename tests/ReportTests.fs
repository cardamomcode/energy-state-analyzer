// # ReportTests
//
// This suite exercises report scoring and rendering scenarios; each case describes the positive result,
// exemption, boundary, or failure contract it protects. Tests are registered by Main.fs.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ReportTests

open Fable.Core

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test
open Energy.Core.Report
open Energy.Core.Violation

/// Serialize a document the way the extension's SARIF export writes it.
[<Emit("JSON.stringify($0, null, 2)")>]
let private stringify (value: obj) : string = jsNative

/// Construct a detached finding with the supplied scenario values so presentation or suppression behavior
/// can be tested without parsing source.
let private violation severity violationType message =
    {
        Line = 0
        Column = 0
        Type = violationType
        Severity = severity
        Message = message
        Hotspots = []
    }

/// Run the named report scoring and rendering scenarios below; each case describes the positive result,
/// exemption, boundary, or failure contract it protects.
let tests =
    testList (
        "Report summaries, rule identities, and SARIF",
        [
            test (
                "summarizeFile scores by severity weight and tallies counts/types",
                fun _ ->
                    let summary =
                        summarizeFile
                            {
                                FilePath = "a.py"
                                Violations =
                                    [
                                        violation Low Complexity "test"
                                        violation Medium Complexity "test"
                                        violation High Complexity "test"
                                        violation High Complexity "test"
                                    ]
                            }

                    assertThat summary.Score (isEqualTo 23)
                    assertThat summary.Counts (isEqualTo { Low = 1; Medium = 1; High = 2 })
                    assertThat (Map.find "complexity" summary.ByType) (isEqualTo 4)
            )
            test (
                "summarize aggregates totals across files",
                fun _ ->
                    let summary =
                        summarize
                            [
                                {
                                    FilePath = "a.py"
                                    Violations = [ violation High Complexity "test" ]
                                }
                                {
                                    FilePath = "b.py"
                                    Violations = [ violation Medium Complexity "test"; violation Low Complexity "test" ]
                                }
                            ]

                    assertThat summary.TotalScore (isEqualTo 14)
                    assertThat summary.TotalCounts (isEqualTo { Low = 1; Medium = 1; High = 1 })
            )
            test (
                "the fail-on level is the lowest severity that blocks, and medium is the default",
                fun _ ->
                    let onlyLow = { Low = 2; Medium = 0; High = 0 }
                    let upToMedium = { Low = 1; Medium = 1; High = 0 }
                    let upToHigh = { Low = 0; Medium = 0; High = 1 }

                    assertThat defaultBlockingSeverity (isEqualTo Medium)
                    assertThat (tryParseSeverity "high") (isEqualTo (Some High))
                    assertThat (tryParseSeverity "High") (isEqualTo None)
                    assertThat (hasViolationsAtOrAbove Low emptyCounts) isFalse
                    assertThat (hasViolationsAtOrAbove Low onlyLow) isTrue
                    assertThat (hasViolationsAtOrAbove Medium onlyLow) isFalse
                    assertThat (hasViolationsAtOrAbove Medium upToMedium) isTrue
                    assertThat (hasViolationsAtOrAbove High upToMedium) isFalse
                    assertThat (hasViolationsAtOrAbove High upToHigh) isTrue
                    assertThat (hasViolationsAtOrAbove Medium upToHigh) isTrue
            )
            test (
                "markdown report includes per-file rows and totals",
                fun _ ->
                    let markdown =
                        summarize
                            [
                                {
                                    FilePath = "a.py"
                                    Violations = [ violation High Complexity "test" ]
                                }
                                {
                                    FilePath = "clean.py"
                                    Violations = []
                                }
                            ]
                        |> renderMarkdownReport

                    assertThat (markdown.Contains("| a.py | 9 | 1 | 0 | 0 |")) isTrue
                    assertThat (markdown.Contains("1 with no findings, 1 with findings")) isTrue
            )
            test (
                "rule IDs are stable and unique across every violation type",
                fun _ ->
                    let ids =
                        [
                            Nesting
                            Complexity
                            Cognitive
                            Naming
                            Coherence
                            Magic
                            Parameters
                            Inversion
                            PrimitiveObsession
                            MatchOpportunity
                            LogicalControlFlow
                            OpaqueBoolean
                            ErrorShadowing
                            Suppression
                            ParseDontValidate
                            RecoveryDominance
                            OversizedRecoveryBlock
                            SyntaxError
                            OversizedBranch
                        ]
                        |> List.map violationRuleId

                    assertThat
                        ids
                        (isEqualTo
                            [
                                "ESA001"
                                "ESA002"
                                "ESA003"
                                "ESA004"
                                "ESA005"
                                "ESA006"
                                "ESA007"
                                "ESA008"
                                "ESA009"
                                "ESA010"
                                "ESA011"
                                "ESA012"
                                "ESA013"
                                "ESA014"
                                "ESA015"
                                "ESA016"
                                "ESA017"
                                "ESA018"
                                "ESA019"
                            ])

                    assertThat (ids |> Set.ofList |> Set.count) (isEqualTo ids.Length)
            )
            test (
                "rule help URIs point to their detector documentation",
                fun _ ->
                    let documentation =
                        [
                            Nesting, "excessive-nesting.md"
                            Complexity, "cyclomatic-complexity.md"
                            Cognitive, "cognitive-complexity.md"
                            Naming, "file-coherence.md"
                            Coherence, "file-coherence.md"
                            Magic, "magic-values.md"
                            Parameters, "parameter-explosion.md"
                            Inversion, "inversion-opportunities.md"
                            PrimitiveObsession, "primitive-obsession.md"
                            MatchOpportunity, "match-opportunities.md"
                            LogicalControlFlow, "logical-operator-control-flow.md"
                            OpaqueBoolean, "opaque-boolean-literal.md"
                            ErrorShadowing, "error-shadowing.md"
                            RecoveryDominance, "recovery-dominance.md"
                            OversizedRecoveryBlock, "oversized-recovery-block.md"
                            OversizedBranch, "oversized-branch.md"
                            Suppression, "suppression.md"
                            ParseDontValidate, "parse-dont-validate.md"
                            SyntaxError, "syntax-errors.md"
                        ]

                    documentation
                    |> List.iter (fun (violationType, document) ->
                        assertThat
                            ((violationHelpUri violationType).EndsWith(document, System.StringComparison.Ordinal))
                            isTrue)
            )
            test (
                "SARIF report exposes standard rules, one-based locations, and remediation messages",
                fun _ ->
                    let finding =
                        { violation High Magic "Extract this literal to a named constant." with
                            Line = 5
                            Column = 12
                        }

                    let sarif =
                        [
                            {
                                FilePath = "agents.fs"
                                Violations = [ finding ]
                            }
                        ]
                        |> Energy.Core.ReportSarif.renderSarif
                        |> stringify

                    assertThat (sarif.Contains("\"version\": \"2.1.0\"")) isTrue
                    assertThat (sarif.Contains("\"ruleId\": \"ESA006\"")) isTrue
                    assertThat (sarif.Contains("\"id\": \"ESA006\"")) isTrue

                    assertThat
                        (sarif.Contains(
                            "\"helpUri\": \"https://github.com/cardamomcode/energy-state-analyzer/tree/main/docs/detectors/magic-values.md\""
                        ))
                        isTrue

                    assertThat (sarif.Contains("\"startLine\": 6")) isTrue
                    assertThat (sarif.Contains("\"startColumn\": 13")) isTrue
                    assertThat (sarif.Contains("Extract this literal to a named constant.")) isTrue
            )
            test (
                "error-boundary rules retain independent SARIF identities",
                fun _ ->
                    let findings =
                        [
                            violation Medium ErrorShadowing "Broad protected scope"
                            violation High RecoveryDominance "Recovery dominance"
                            violation Medium OversizedRecoveryBlock "Oversized recovery block"
                        ]

                    let results =
                        [
                            {
                                FilePath = "recovery.py"
                                Violations = findings
                            }
                        ]

                    let sarif = results |> Energy.Core.ReportSarif.renderSarif |> stringify

                    for kind in [ ErrorShadowing; RecoveryDominance; OversizedRecoveryBlock ] do
                        assertThat (sarif.Contains(violationRuleId kind)) isTrue
                        assertThat (sarif.Contains(violationDisplayName kind)) isTrue
                        assertThat (sarif.Contains(violationHelpUri kind)) isTrue
            )
        ]
    )
