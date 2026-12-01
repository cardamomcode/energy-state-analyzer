// # CliModes
//
// CLI modes turn ordered file analyses into reports and process status. Scan mode resolves inputs and
// blocks on medium/high findings; diff mode reads base source through git and blocks only score
// regressions. A missing base source is reported as a new file. Analysis errors stop report production;
// output goes to stdout and diagnostics to stderr.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.CliModes

open System.Threading.Tasks

open Fable.Core.JsInterop

open Energy.CliNode
open Energy.CliRuntime
open Energy.Core.Analyze
open Energy.Core.NodeInterop
open Energy.Core.Esaignore
open Energy.Core.FsPath
open Energy.Core.Paths
open Energy.Core.Report
open Energy.Core.ReportDiff
open Energy.Core.ReportHuman
open Energy.Core.Scan
open Energy.Core.Violation
// decision: mode dispatch intentionally re-opens every CLI surface (nodes, runtime, scan, reports,
// languages) so each mode reads as one wiring block — splitting it would scatter the entry points.
//esa-ignore: coherence
open Energy.Languages.Registry

/// Represent the renderable report formats plus agent-only JSON as an exhaustive DU.
///
/// decision: the report format is a closed set of CLI choices, so it is a DU rather than a free
/// string — this is what keeps the render dispatch below from being a stringly-typed match (the
/// primitive-obsession detector's stringly-control-flow check) and makes the selection exhaustive at
/// compile time. The `--report` flag still takes a string; parseReportFormat maps it onto the DU.
type ReportFormat =
    | Human
    | Markdown
    | Sarif
    | Json

/// Map external report names and aliases onto the closed internal format set.
let private reportFormats =
    Map.ofList
        [
            "human", Human
            "md", Markdown
            "markdown", Markdown
            "sarif", Sarif
            "json", Json
        ]

/// Parse a report format at the CLI edge without accepting misspelled values.
let parseReportFormat (text: string) : Result<ReportFormat, string> =
    match Map.tryFind text reportFormats with
    | Some report -> Ok report
    | None -> Error("Unsupported report format: " + text)

/// Accepted command forms, threshold flags, and switches, one terminal line per entry.
let private usageLines =
    [
        "Usage: energy-state-cli <path...> [--report json|md|human|sarif] [options]        (scan files, directories, or dir/**/*.ext)"
        "       energy-state-cli --base-ref <ref> [<path...>] [--report json|md] [options]  (diff HEAD against a base ref)"
        "Thresholds: --medium-nesting N --high-nesting N --medium-cyclomatic N --high-cyclomatic N --medium-cognitive N --high-cognitive N --medium-parameter-count N --high-parameter-count N"
        "Options: --config <path> (read this .esaconfig.json instead of searching upward from the current directory)"
        "         --fail-on low|medium|high (scan mode: lowest severity that exits 1; default medium)"
        "         --only <rules> | --disable <rules> (comma-separated report types, e.g. magic,coherence)"
        "         --include-test-files (also flag magic numbers, magic strings, and opaque booleans in test files)"
        "         --help, --version"
        "Exit codes: 0 no finding at or above --fail-on, 1 such a finding or a worsened file, 2 usage or configuration error"
    ]

/// Print usage to stderr without exiting, for a command line that cannot be run.
let printUsage () = usageLines |> List.iter error

/// Print usage to stdout without exiting, for an explicit request for help.
let printHelp () = usageLines |> List.iter output

/// Print the version of the installed package, read from the package.json beside the bundle directory.
///
/// decision: the version is read at run time from the shipped package.json, the file ShipIt bumps, so no
/// build step has to copy it into the bundle.
let printVersion () =
    readFileSyncSafe (joinPath (joinPath bundleDirectory (Path "..")) (Path "package.json")) (Encoding "utf8")
    |> Result.bind jsonParseResult
    |> Result.map (fun package -> string<obj> package?version)
    |> Result.defaultValue "unknown"
    |> output

/// Serialize a finding with zero-based location, stable type and severity names, remediation text, and
/// hotspot line weights.
let private violationJson violation =
    let hotspots =
        violation.Hotspots
        |> List.map (fun hotspot -> createObj [ "line" ==> hotspot.Line; "weight" ==> hotspot.Weight ])
        |> List.toArray

    createObj
        [
            "line" ==> violation.Line
            "column" ==> violation.Column
            "type" ==> violationTypeName violation.Type
            "severity" ==> severityName violation.Severity
            "message" ==> violation.Message
            "hotspots" ==> hotspots
        ]

/// Render per-file and aggregate JSON for agent consumers from raw results.
///
/// decision: composes JSON report rows from FileResult rather than FileSummary so agent consumers
/// receive the same location and remediation message as VS Code without changing summary consumers.
///
/// decision: files with no violations are omitted from `files` to keep agent-facing reports
/// compact — a clean file's row is only zeros. `filesScanned` preserves the distinction between
/// "every file was clean" and "nothing matched", which would otherwise both read as `"files": []`.
let summaryJson results =
    let summary = summarize results

    let files =
        results
        |> List.filter (fun result -> result.Violations <> [])
        |> List.map (fun result ->
            let file = summarizeFile result

            createObj
                [
                    "filePath" ==> file.FilePath
                    "score" ==> file.Score
                    "counts"
                    ==> createObj
                            [
                                "low" ==> file.Counts.Low
                                "medium" ==> file.Counts.Medium
                                "high" ==> file.Counts.High
                            ]
                    "byType"
                    ==> (file.ByType
                         |> Map.toList
                         |> List.map (fun (key, value) -> key ==> value)
                         |> createObj)
                    "violations" ==> (result.Violations |> List.map violationJson |> List.toArray)
                ])
        |> List.toArray

    createObj
        [
            "files" ==> files
            "filesScanned" ==> results.Length
            "totalScore" ==> summary.TotalScore
            "totalCounts"
            ==> createObj
                    [
                        "low" ==> summary.TotalCounts.Low
                        "medium" ==> summary.TotalCounts.Medium
                        "high" ==> summary.TotalCounts.High
                    ]
        ]

/// Serialize ordered diff entries, retaining an absent base score for new files and lowercase status names.
let private diffJson entries =
    entries
    |> List.map (fun entry ->
        let status =
            match entry.Status with
            | New -> "new"
            | Improved -> "improved"
            | Worsened -> "worsened"
            | Unchanged -> "unchanged"

        createObj
            [
                "filePath" ==> entry.FilePath
                "baseScore" ==> entry.BaseScore
                "headScore" ==> entry.HeadScore
                "delta" ==> entry.Delta
                "status" ==> status
            ])
    |> List.toArray
    |> box

/// Resolve supported inputs and analyze them sequentially, then print the selected report. Analysis failure
/// prints an error and exits 1 without a partial report; medium or high findings also exit 1 after
/// reporting, otherwise exit 0.
let runScan
    (paths: string list)
    (thresholds: AnalyzeThresholds)
    (reportFormat: ReportFormat)
    (failOn: Severity)
    : Task<unit> =
    task {
        let! analysis = analyzeFiles (resolveSupportedFiles paths (cwd ())) thresholds

        match analysis with
        | Error analysisError ->
            error ("energy-state-cli failed: " + analysisErrorMessage analysisError)
            exit 1
        | Ok results ->
            let summary = summarize results

            output (
                match reportFormat with
                | Human -> renderHumanReport results
                | Markdown -> renderMarkdownReport summary
                | Sarif -> stringify (Energy.Core.ReportSarif.renderSarif results)
                | Json -> stringify (summaryJson results)
            )

            exit (
                if hasViolationsAtOrAbove failOn summary.TotalCounts then
                    1
                else
                    0
            )
    }

/// Read non-deleted paths changed between the merge base and HEAD using git diff. Blank rows are removed;
/// git failures propagate to the CLI boundary.
let private changedFilesFromGit baseRef =
    execFileSync
        "git"
        [| "diff"; "--name-only"; "--diff-filter=d"; baseRef + "...HEAD" |]
        (createObj [ "encoding" ==> "utf8" ])
    |> fun result ->
        result.Split('\n')
        |> Array.map _.Trim()
        |> Array.filter ((<>) "")
        |> Array.toList

/// Read a file's source at a git reference, treating a missing ref as a new or renamed file.
///
/// decision: a missing base version is a normal newly-added/renamed file, not a failed analysis;
/// git's own stderr is intentionally suppressed so one concise explanatory line is emitted.
let private readAtRef reference filePath =
    // decision: use the safe exec binding so a missing/renamed ref becomes None (a normal new file)
    // instead of a thrown exception — no try/with here for the error-shadowing detector to flag.
    match
        execFileSyncSafe
            "git"
            [| "show"; reference + ":" + filePath |]
            (createObj [ "encoding" ==> "utf8"; "stdio" ==> [| "ignore"; "pipe"; "ignore" |] ])
    with
    | Ok output -> Some output
    | Error _ ->
        error (
            "energy-state-cli: could not read "
            + filePath
            + " at "
            + reference
            + " (new file or rename) — treating as new"
        )

        None

/// Collect base and head summaries while preserving the first analysis failure.
let rec private analyzeChanged baseRef thresholds files bases heads =
    task {
        match files with
        | [] -> return Ok(List.rev bases, List.rev heads)
        | filePath :: remaining ->
            let! headAnalysis = analyzePath (Path filePath) thresholds

            match headAnalysis with
            | Error analysisError -> return Error analysisError
            | Ok headViolations ->
                let head =
                    summarizeFile
                        {
                            FilePath = filePath
                            Violations = headViolations
                        }

                match readAtRef baseRef filePath with
                | None -> return! analyzeChanged baseRef thresholds remaining bases (head :: heads)
                | Some baseSource ->
                    let! baseAnalysis = analyzeFile (Path filePath) baseSource thresholds

                    match baseAnalysis with
                    | Error analysisError -> return Error analysisError
                    | Ok baseViolations ->
                        let baseSummary =
                            summarizeFile
                                {
                                    FilePath = filePath
                                    Violations = baseViolations
                                }

                        return! analyzeChanged baseRef thresholds remaining (baseSummary :: bases) (head :: heads)
    }

/// Analyze changed files and render their score differences against a git reference.
let runDiff
    (baseRef: string)
    (explicitPaths: string list)
    (thresholds: AnalyzeThresholds)
    (reportFormat: ReportFormat)
    : Task<unit> =
    task {
        let rootDir = cwd ()
        let patterns = loadIgnorePatterns rootDir

        let changed =
            (if explicitPaths.IsEmpty then
                 changedFilesFromGit baseRef
             else
                 explicitPaths)
            |> List.filter (fun filePath ->
                resolveLanguageForFile filePath |> Option.isSome && existsSync (Path filePath))
            |> List.filter (fun filePath -> not (isIgnored (resolvePath (Path filePath)) (Path rootDir) patterns))

        let! analysis = analyzeChanged baseRef thresholds changed [] []

        match analysis with
        | Error analysisError ->
            error ("energy-state-cli failed: " + analysisErrorMessage analysisError)
            exit 1
        | Ok(bases, heads) ->
            let entries = diffSummaries bases heads

            output (
                if reportFormat = Markdown then
                    renderDiffMarkdown entries baseRef
                else
                    stringify (diffJson entries)
            )

            // invariant: diff mode blocks only regressions; existing debt and newly added files are
            // reported but do not fail a PR until their score worsens relative to the base revision.
            exit (
                if entries |> List.exists (fun entry -> entry.Status = Worsened) then
                    1
                else
                    0
            )
    }
