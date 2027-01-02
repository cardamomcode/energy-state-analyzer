// # Report
//
// The findings of one file become an additive severity summary, by which the high energy files view ranks
// the files. Scores use the fixed weights 1/4/9, the same as the command line's reports
// (crates/esa-core/src/report.rs).
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Report

open Energy.Core.Violation

/// Scoring weights for severity counts, kept as named constants at the top of this module.
///
/// decision: scoring weights are the published report/diff continuity metric (1/4/9); only the
/// low weight is 1, so the medium and high weights become named constants at the top of the module
/// rather than in Core.Config, keeping them visible next to the module's other declarations.
let private mediumWeight = 4
/// Weight of each high-severity finding in the published additive report score.
let private highWeight = 9

/// Counts of findings in each severity band, independent of detector category.
type SeverityCounts = { Low: int; Medium: int; High: int }

/// One analyzed file's report path and detached findings; an empty list records a successfully scanned
/// clean file.
type FileResult =
    {
        FilePath: string
        Violations: EnergyViolation list
    }

/// A file's additive score, severity counts, and counts keyed by stable violation-type names.
type FileSummary =
    {
        FilePath: string
        Score: int
        Counts: SeverityCounts
        ByType: Map<string, int>
    }

/// Zero findings in every severity band, the start of a file's count.
let private emptyCounts = { Low = 0; Medium = 0; High = 0 }

/// Increment only the severity band of one finding, retaining all other counts.
let private addViolation counts violation =
    match violation.Severity with
    | Low -> { counts with Low = counts.Low + 1 }
    | Medium ->
        { counts with
            Medium = counts.Medium + 1
        }
    | High -> { counts with High = counts.High + 1 }

/// Calculate the additive report metric: low plus four times medium plus nine times high counts.
let private score counts =
    counts.Low + mediumWeight * counts.Medium + highWeight * counts.High

/// Aggregate one file's violations into a weighted score, severity counts, and per-type breakdown.
///
/// invariant: weights 1/4/9 are the published report/diff continuity metric; only structured
/// severity contributes, never numbers embedded in detector messages.
let summarizeFile result =
    let counts = result.Violations |> List.fold addViolation emptyCounts

    let byType =
        result.Violations
        |> List.fold
            (fun types violation ->
                let name = violationTypeName violation.Type
                Map.change name (Option.defaultValue 0 >> (+) 1 >> Some) types)
            Map.empty

    {
        FilePath = result.FilePath
        Score = score counts
        Counts = counts
        ByType = byType
    }
