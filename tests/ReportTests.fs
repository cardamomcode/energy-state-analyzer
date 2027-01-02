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
                "a severity is read from its public name only",
                fun _ ->
                    assertThat (tryParseSeverity "high") (isEqualTo (Some High))
                    assertThat (tryParseSeverity "High") (isEqualTo None)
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
                            Suppression
                            ParseDontValidate
                            SyntaxError
                            OversizedBlock
                            ImpedanceMismatch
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
                                "ESA014"
                                "ESA015"
                                "ESA018"
                                "ESA019"
                                "ESA020"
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
                            OversizedBlock, "oversized-block.md"
                            Suppression, "suppression.md"
                            ParseDontValidate, "parse-dont-validate.md"
                            SyntaxError, "syntax-errors.md"
                            ImpedanceMismatch, "impedance-mismatch.md"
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
        ]
    )
