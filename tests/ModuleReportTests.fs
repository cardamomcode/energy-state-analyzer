// # ModuleReportTests
//
// This suite reads analysis-module responses into findings; each case describes the positive result or
// failure contract it protects. It needs no module: responses are written out as text.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ModuleReportTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.AnalysisError
open Energy.Core.Violation
open Energy.Extension.ModuleReport

let private fileName = "src/a.py"

/// The spelling of a finding's type in a module response; it may be one this build does not know.
type private WireType = WireType of string

/// The spelling of a finding's severity in a module response; it may be one this build does not know.
type private WireSeverity = WireSeverity of string

/// One finding as the module writes it, without hotspots.
let private finding (line: int) (WireType kind) (WireSeverity severity) =
    sprintf
        "{\"line\":%d,\"column\":0,\"type\":\"%s\",\"severity\":\"%s\",\"message\":\"m\",\"hotspots\":[]}"
        line
        kind
        severity

/// A response reporting the given findings, written as the module writes it.
let private reportOf (violations: string) =
    "{\"report\":{\"files\":[{\"filePath\":\"src/a.py\",\"violations\":["
    + violations
    + "]}],\"filesScanned\":1}}"

let private failureOf response =
    match violationsFromResponse fileName response with
    | Error(AnalysisFailed(_, message)) -> message
    | other -> failwith ("Expected an analysis failure, got " + string other)

/// Run the named response-reading scenarios below.
let tests =
    testList (
        "Extension analysis-module responses",
        [
            test (
                "a finding keeps its position, type, severity, message, and hotspots",
                fun _ ->
                    let response =
                        reportOf
                            """{"line":3,"column":4,"type":"cognitive","severity":"high","message":"Too tangled","hotspots":[{"line":5,"weight":2},{"line":6,"weight":-1}]}"""

                    let expected =
                        {
                            Line = 3
                            Column = 4
                            Type = Cognitive
                            Severity = High
                            Message = "Too tangled"
                            Hotspots = [ { Line = 5; Weight = 2 }; { Line = 6; Weight = -1 } ]
                        }

                    assertThat (violationsFromResponse fileName response) (isEqualTo (Ok [ expected ]))
            )
            test (
                "findings keep the order the module reports them in",
                fun _ ->
                    let response =
                        reportOf (
                            finding 9 (WireType "magic") (WireSeverity "low")
                            + ","
                            + finding 2 (WireType "syntax-error") (WireSeverity "low")
                        )

                    let types =
                        violationsFromResponse fileName response
                        |> Result.map (List.map (fun violation -> violation.Line, violation.Type))

                    assertThat types (isEqualTo (Ok [ 9, Magic; 2, SyntaxError ]))
            )
            test (
                "a report that lists no file means the file has no findings",
                fun _ ->
                    let response = """{"report":{"files":[],"filesScanned":1}}"""
                    assertThat (violationsFromResponse fileName response) (isEqualTo (Ok []))
            )
            test (
                "a module error is a failure carrying the module's message",
                fun _ ->
                    assertThat
                        (failureOf """{"error":"Invalid configuration: unknown key"}""")
                        (isEqualTo "Invalid configuration: unknown key")
            )
            test (
                "a finding of an unknown type or severity fails the whole response",
                fun _ ->
                    let failure kind severity =
                        failureOf (reportOf (finding 1 kind severity))

                    assertThat
                        (failure (WireType "brand-new-rule") (WireSeverity "low"))
                        (isEqualTo "unknown finding type brand-new-rule")

                    assertThat
                        (failure (WireType "magic") (WireSeverity "critical"))
                        (isEqualTo "unknown severity critical")
            )
            test (
                "a response that is not JSON, or has neither key, is a failure",
                fun _ ->
                    assertThat ((failureOf "{").StartsWith "the analysis module returned an unreadable response") isTrue

                    assertThat (failureOf "{}") (isEqualTo "the analysis module returned neither a report nor an error")
            )
        ]
    )
