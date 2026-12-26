// # ExtensionPresentationTests
//
// This suite exercises pure editor presentation scenarios; each case describes the positive result,
// exemption, boundary, or failure contract it protects. Tests are registered by Main.fs.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ExtensionPresentationTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Config
open Energy.Core.Violation
open Energy.Extension.ConfigurationValues
open Energy.Extension.DecorationModel
open Energy.Extension.DiagnosticModel

/// Construct a detached finding without hotspots from the supplied scenario values so presentation or
/// suppression behavior can be tested without parsing source.
let private violation line column severity violationType message =
    {
        Line = line
        Column = column
        Type = violationType
        Severity = severity
        Message = message
        Hotspots = []
    }

/// Setting reader that returns every supplied fallback, modeling an editor with no setting overrides.
let private defaults =
    {
        Bool = fun _ _ fallback -> fallback
        Float = fun _ _ fallback -> fallback
        String = fun _ _ fallback -> fallback
        GlobalBool = fun _ fallback -> fallback
    }

/// Run the named pure editor presentation scenarios below; each case describes the positive result,
/// exemption, boundary, or failure contract it protects.
let tests =
    testList (
        "Extension presentation and configuration",
        [
            test (
                "an editor without overrides switches nothing off and leaves test files out",
                fun _ ->
                    let switches = readSwitches defaults
                    assertThat switches.Disabled (isEqualTo [])
                    assertThat switches.Enabled (isEqualTo [])
                    assertThat switches.IncludeTestFiles isFalse
            )
            test (
                "an opt-in check is switched on by its setting and is never listed as switched off",
                fun _ ->
                    let withSetting value =
                        readSwitches
                            { defaults with
                                Bool =
                                    fun section key fallback ->
                                        if section = "impedanceMismatch" && key = "enabled" then
                                            value
                                        else
                                            fallback
                            }

                    assertThat (withSetting true).Enabled (isEqualTo [ "impedanceMismatch" ])
                    assertThat (withSetting false).Enabled (isEqualTo [])
                    assertThat (withSetting false).Disabled (isEqualTo [])
            )
            test (
                "reads the switched-off checks, test-file inclusion, and colors from settings",
                fun _ ->
                    let reader =
                        { defaults with
                            Float =
                                fun section key fallback ->
                                    match section, key with
                                    | "colors", "backgroundOpacity" -> 0.25
                                    | _ -> fallback
                            Bool =
                                fun section key fallback ->
                                    match section, key with
                                    | "inversion", "enabled" -> false
                                    | "oversizedBlock", "enabled" -> false
                                    | "parseDontValidate", "enabled" -> false
                                    | "magicNumber", "enabled" -> false
                                    | "nesting", "enabled" -> false
                                    | "cyclomaticComplexity", "enabled" -> true
                                    | _ -> fallback
                            GlobalBool =
                                fun key fallback ->
                                    match key with
                                    | "includeTestFiles" -> true
                                    | _ -> fallback
                            String =
                                fun section key fallback ->
                                    if section = "colors" && key = "highEnergy" then
                                        "#112233"
                                    else
                                        fallback
                        }

                    let switches = readSwitches reader
                    let colors = readEnergyColors reader

                    assertThat
                        switches.Disabled
                        (isEqualTo [ "nesting"; "parseDontValidate"; "inversion"; "oversizedBlock"; "magicNumber" ])

                    assertThat switches.IncludeTestFiles isTrue
                    assertThat colors.HighEnergy (isEqualTo "#112233")
                    assertThat colors.BackgroundOpacity (isEqualTo 0.25)
            )
            test (
                "Problems on one line retain the code of every rule",
                fun _ ->
                    let findings =
                        [
                            violation 2 4 Medium Complexity "High cyclomatic complexity"
                            violation 2 4 High Cognitive "High cognitive complexity"
                            violation 8 4 Medium OversizedBlock "Oversized block"
                        ]

                    let specs = diagnosticSpecs findings
                    assertThat specs.Length (isEqualTo 2)
                    let callable = specs |> List.find (fun spec -> spec.Range.Line = 2)
                    assertThat (callable.Code.Contains("ESA002")) isTrue
                    assertThat (callable.Code.Contains("ESA003")) isTrue
                    let block = specs |> List.find (fun spec -> spec.Range.Line = 8)
                    assertThat block.Code (isEqualTo "ESA019")
            )
            test (
                "maps violation categories to their editor ranges and rejects malformed colors",
                fun _ ->
                    let coherence = violation 2 8 High Coherence "sprawl"
                    let complexity = violation 3 6 Medium Complexity "complex"
                    let element = violation 4 6 Low Magic "magic"

                    assertThat
                        (rangeFor "  class Thing:" coherence)
                        (isEqualTo
                            {
                                StartLine = 2
                                StartColumn = 0
                                EndLine = 2
                                EndColumn = 14
                            })

                    assertThat
                        (rangeFor "    def complex():" complexity)
                        (isEqualTo
                            {
                                StartLine = 3
                                StartColumn = 4
                                EndLine = 3
                                EndColumn = 18
                            })

                    assertThat
                        (rangeFor "  key = 123" element)
                        (isEqualTo
                            {
                                StartLine = 4
                                StartColumn = 6
                                EndLine = 4
                                EndColumn = 11
                            })

                    assertThat (hexToRgba "not-a-color" 0.1 "#fb8500") (isEqualTo "rgba(251, 133, 0, 0.1)")
            )
            test (
                "normalizes complexity heat per violation and ignores out-of-range hotspots",
                fun _ ->
                    let complex =
                        { violation 0 0 Medium Complexity "complex" with
                            Hotspots = [ { Line = 1; Weight = 1 }; { Line = 2; Weight = 4 }; { Line = 9; Weight = 4 } ]
                        }

                    let ranges =
                        heatRanges
                            (LineCount 4)
                            (fun line -> [| "zero"; "one"; "two"; "three" |].[line])
                            (BandCount 4)
                            [ complex ]

                    assertThat ranges.[1].Length (isEqualTo 1)
                    assertThat ranges.[1].[0].StartLine (isEqualTo 1)
                    assertThat ranges.[3].Length (isEqualTo 1)
                    assertThat ranges.[3].[0].StartLine (isEqualTo 2)
            )
            test (
                "groups Problems findings by line with leading severity, tags, and combined codes",
                fun _ ->
                    let specs =
                        diagnosticSpecs
                            [
                                violation 8 12 Low Magic "magic"
                                violation 8 4 High Complexity "complex"
                                violation 8 7 Medium Nesting "nested"
                            ]

                    let spec = List.exactlyOne specs
                    assertThat spec.Severity (isEqualTo ProblemSeverity.Error)
                    assertThat spec.Range.StartColumn (isEqualTo 4)
                    assertThat spec.Message (isEqualTo "complex | nested | magic")
                    assertThat spec.Code (isEqualTo "ESA002,ESA001,ESA006")
                    assertThat spec.Tags (isEqualTo [ Deprecated; Unnecessary ])
            )
        ]
    )
