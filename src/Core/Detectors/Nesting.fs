// # Nesting
//
// Nesting analysis tracks the number of enclosing adapter-declared control nodes. It reports a control
// node only when its incoming depth strictly exceeds the medium threshold, escalating past the high
// threshold. Traversal preserves parent-before-child and sibling source order; the shared pipeline owns
// enable gating.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.Nesting

open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.TreeSitter
open Energy.Core.Context

// Nesting detector.
//
// Flags control-flow nodes (if/for/while/with/try/match, per the language adapter) nested deeper
// than the medium threshold; severity escalates to high past the high threshold. Each violation is
// anchored at the control node's start position.

/// Analyze nesting in source order, reporting control nodes whose incoming depth strictly exceeds
/// the medium threshold and escalating past the high threshold. The pipeline owns enable gating.
///
/// decision: default nesting thresholds live in Core.Config as the single source of truth; this
/// detector reads them from ctx.Options and keeps no module-level copy.
/// decision: a control node reports before the control nodes nested in it, and siblings report left
/// to right, so findings follow source order.
let analyzeNesting (ctx: AnalysisContext) : AnalysisContext =
    /// Increase descendant depth only at control nodes; compare this node's incoming depth against
    /// strict reporting boundaries.
    let rec traverse (node: Node) (depth: int) : EnergyViolation list =
        let isControl = ctx.Language.NestingControlTypes |> List.contains (nodeType node)
        let nextDepth = if isControl then depth + 1 else depth

        let childResults = nodeChildren node |> List.collect (fun c -> traverse c nextDepth)

        if isControl && depth > ctx.Options.Nesting.MediumThreshold then
            let pos = ctx.Positions.toPosition (nodeStartIndex node)

            let severity =
                if depth > ctx.Options.Nesting.HighThreshold then
                    High
                else
                    Medium

            let v =
                {
                    Line = pos.Line
                    Column = pos.Column
                    Type = Nesting
                    Severity = severity
                    Message = sprintf "Excessive nesting depth: %d. Consider extracting." depth
                    Hotspots = []
                }

            v :: childResults
        else
            childResults

    let findings = traverse ctx.Tree 0
    addViolations findings ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Detector =
    {
        Name = "nesting"
        IsEnabled = fun options -> options.Nesting.Enabled
        Run = analyzeNesting
    }
