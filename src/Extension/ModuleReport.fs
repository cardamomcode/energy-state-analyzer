// # ModuleReport
//
// Reads an analysis module's JSON response into findings. The response holds either `report`, the CLI's
// JSON scan report for the one file analyzed, or `error` (crates/esa-wasm/src/request.rs). Pure: text in,
// findings or a typed failure out, so it is tested without a module.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.ModuleReport

open Fable.Core
open Fable.Core.JsInterop

open Energy.Core.AnalysisError
open Energy.Core.Violation

[<Emit("JSON.parse($0)")>]
let private parse (text: string) : obj = nativeOnly

[<Emit("Array.isArray($0) ? $0 : []")>]
let private items (value: obj) : obj array = nativeOnly

[<Emit("typeof $0 === 'string'")>]
let private isText (value: obj) : bool = nativeOnly

/// Read one finding, or the reason it cannot be read.
///
/// invariant: a finding whose type or severity this version does not know is a failure, never a finding
/// dropped in silence, so a module newer than its host cannot make a file look cleaner than it is.
let private violationOf (finding: obj) : Result<EnergyViolation, string> =
    let typeName: string = finding?``type``
    let severityName: string = finding?severity

    match tryParseViolationType typeName, tryParseSeverity severityName with
    | None, _ -> Error("unknown finding type " + typeName)
    | _, None -> Error("unknown severity " + severityName)
    | Some kind, Some severity ->
        Ok
            {
                Line = finding?line
                Column = finding?column
                Type = kind
                Severity = severity
                Message = finding?message
                Hotspots =
                    items finding?hotspots
                    |> Array.map (fun hotspot ->
                        {
                            Line = hotspot?line
                            Weight = hotspot?weight
                        })
                    |> Array.toList
            }

/// Collect every finding, or the first reason one cannot be read.
let private violationsOf (findings: obj array) : Result<EnergyViolation list, string> =
    (Ok [], findings)
    ||> Array.fold (fun collected finding ->
        collected
        |> Result.bind (fun violations -> violationOf finding |> Result.map (fun violation -> violation :: violations)))
    |> Result.map List.rev

/// Read the findings of the one file a response reports on.
///
/// invariant: a response that is not JSON, carries `error`, or carries neither key is a failure. A report
/// that lists no file means the file has no findings.
let violationsFromResponse (fileName: string) (responseText: string) : Result<EnergyViolation list, AnalysisError> =
    let failed message =
        Error(AnalysisFailed(fileName, message))

    try
        let response = parse responseText

        if isText response?error then
            failed response?error
        elif isNull response?report then
            failed "the analysis module returned neither a report nor an error"
        else
            match items response?report?files |> Array.tryHead with
            | None -> Ok []
            | Some file ->
                violationsOf (items file?violations)
                |> Result.mapError (fun message -> AnalysisFailed(fileName, message))
    with error ->
        failed ("the analysis module returned an unreadable response: " + string<exn> error)
