// # Cyclomatic
//
// Cyclomatic scoring builds a reduced connected control-flow multigraph for each callable and computes E
// minus N plus 2P. Boolean and multi-way decisions add outcome edges; straight-line statements do not.
// Nested callable bodies are analyzed separately, and the parallel hotspot walk uses the same decision
// policy for editor heat ranges.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.Cyclomatic

open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.TreeSitter
open Energy.Core.Context

// Cyclomatic complexity detector.
//
// Flags functions whose cyclomatic complexity exceeds the medium threshold; severity escalates to
// high past the high threshold. Complexity is McCabe's V(G) = E - N + 2P over a reduced control-
// flow graph: non-branching code is collapsed, while every control-flow alternative remains an
// edge. A violation is anchored at the function's start position and carries per-line hotspots
// weighted by nesting depth so callers can paint a heatmap of where complexity piles up.

// decision: cyclomatic thresholds live in Core.Config as the single source of truth; this detector
// reads them from ctx.Options and keeps no module-level copy.

/// Reduced graph vertices: entry and exit delimit one callable; each decision carries a local identity.
type private FlowNode =
    | Entry
    | Exit
    | Decision of int

/// Distinguish the root being scored from descendants where a new callable boundary must stop graph
/// traversal.
type private CallableScope =
    | RootCallable
    | NestedCallable

/// One directed edge in the reduced control-flow multigraph; repeated endpoints represent distinct outcomes
/// and must remain separate.
type private FlowEdge = { From: FlowNode; To: FlowNode }

/// Reduced callable graph with nodes, outcome edges, and one exit-predecessor entry per current exit edge.
type private ControlFlowGraph =
    {
        Nodes: FlowNode list
        Edges: FlowEdge list
        ExitPredecessors: FlowNode list
    }

/// Seed the reduced control-flow graph with the single Entry→Exit path.
///
/// decision: represents a reduced control-flow multigraph so the reported value remains McCabe's
/// E - N + 2P while irrelevant straight-line statements do not inflate the graph.
/// invariant: every current path to Exit appears once in ExitPredecessors and has one matching edge.
let private initialGraph =
    {
        Nodes = [ Entry; Exit ]
        Edges = [ { From = Entry; To = Exit } ]
        ExitPredecessors = [ Entry ]
    }

/// Name the fixed terms in McCabe's E - N + 2P formula.
///
/// decision: names the fixed terms in McCabe's E - N + 2P so the calculation stays recognisable
/// without treating its mathematical constants as unexplained literals.
/// invariant: every function graph is connected, so P is exactly one.
let private connectedComponents = 1
/// Multiplier of the connected-component count in McCabe's E minus N plus 2P formula.
let private mccabeComponentMultiplier = 2

/// Insert a decision before the current exit edges and replace them with the requested number of outcome
/// edges. Duplicate outcome edges preserve multi-way path contributions.
/// before and after are E - N + 2; outcomes is the new branch count. Requires the exit-edge
/// invariant above and host arithmetic within range; connectivity and adapter semantics are separate.
///
/// lean: `def AddDecisionContract (outcomes : Nat) (before after : Int) : Prop := after = before + outcomes - 1`
let private addDecision (outcomes: int) (graph: ControlFlowGraph) : ControlFlowGraph =
    let decision = Decision graph.Nodes.Length

    let continuingEdges =
        graph.ExitPredecessors
        |> List.map (fun predecessor -> { From = predecessor; To = decision })

    let outcomeEdges = List.replicate outcomes { From = decision; To = Exit }

    {
        Nodes = decision :: graph.Nodes
        Edges =
            (graph.Edges |> List.filter (fun edge -> edge.To <> Exit))
            @ continuingEdges
            @ outcomeEdges
        ExitPredecessors = List.replicate outcomes decision
    }

/// A decision point is any of: a language-declared decision node type, a boolean operator (and/or —
/// matched separately since several grammars reuse one generic binary-expression node for every
/// infix operator instead of giving and/or their own), or a try-statement's else clause. Factored
/// into one predicate so graph construction and the hotspot walk agree on exactly what counts.
let private isDecisionPoint (language: LanguageAdapter) (node: Node) : bool =
    language.DecisionNodeTypes |> List.contains (nodeType node)
    || language.GetBooleanOperator node |> Option.isSome
    || language.IsTryElseClause node

/// Use two outcomes for boolean decisions, otherwise the adapter's branch count or a binary fallback.
///
/// decision: a decision has at least one outcome. A dispatch without arms, such as Rust's
/// `match never {}`, would otherwise count none and lower the callable's complexity.
let private decisionOutcomes (language: LanguageAdapter) (node: Node) : int =
    if language.GetBooleanOperator node |> Option.isSome then
        2
    else
        language.CyclomaticBranchCount node |> Option.defaultValue 2 |> max 1

/// Identify syntax that starts one or more independently reportable callables.
let private isCallableBoundary (language: LanguageAdapter) (node: Node) =
    language.GetCallableViews node |> List.isEmpty |> not

/// A nested callable's graph is never folded into its parent: it is scored separately by
/// analyzeFunctionComplexity's traversal. Each decision replaces the graph's current Exit edges
/// with its outcomes, which preserves a connected graph and makes multi-way branches explicit.
let rec private buildControlFlowGraph
    (language: LanguageAdapter)
    (node: Node)
    (scope: CallableScope)
    (graph: ControlFlowGraph)
    : ControlFlowGraph =
    let nextGraph =
        if isDecisionPoint language node then
            addDecision (decisionOutcomes language node) graph
        else
            graph

    // invariant: a nested callable is scored separately, never folded into its parent.
    if scope = NestedCallable && isCallableBoundary language node then
        nextGraph
    else
        nodeChildren node
        |> List.fold (fun current child -> buildControlFlowGraph language child NestedCallable current) nextGraph

/// Calculate McCabe complexity from the explicit reduced control-flow graph.
///
/// decision: calculates McCabe complexity from the explicit reduced graph rather than treating an
/// AST decision count as the metric. Each function graph has one connected component (P = 1).
let complexityOf (language: LanguageAdapter) (functionNode: Node) : int =
    let graph = buildControlFlowGraph language functionNode RootCallable initialGraph

    graph.Edges.Length - graph.Nodes.Length
    + mccabeComponentMultiplier * connectedComponents

/// Calculate one callable view's McCabe complexity from its grammar-normalized body.
let private complexityOfCallable (language: LanguageAdapter) (callable: CallableView) =
    complexityOf language callable.Body

/// Locate every decision point weighted by nesting depth so callers can render a per-line heatmap.
///
/// decision: locate every decision point and weight it by nesting depth so callers can render a
/// per-line heatmap of where complexity piles up; multi-way branches carry their full contribution.
let rec private findCyclomaticHotspots
    (language: LanguageAdapter)
    (positions: PositionLookup)
    (node: Node)
    (depth: int)
    (scope: CallableScope)
    : Hotspot list =
    let dp = isDecisionPoint language node

    let thisHotspot: Hotspot list =
        if dp then
            let pos = positions.toPosition (nodeStartIndex node)

            let contribution = decisionOutcomes language node - 1

            [
                {
                    Line = pos.Line
                    Weight = contribution * (1 + depth)
                }
            ]
        else
            []

    // invariant: mirrors buildControlFlowGraph's traversal exactly — a nested callable is
    // hotspotted separately as its own violation, never folded into this one.
    if scope = NestedCallable && isCallableBoundary language node then
        thisHotspot
    else
        let nextDepth = if dp then depth + 1 else depth

        // decision: hotspots are listed parent before its subtree and siblings left to right, so they
        // follow source order.
        thisHotspot
        @ (nodeChildren node
           |> List.collect (fun child -> findCyclomaticHotspots language positions child nextDepth NestedCallable))

/// Report one callable when its independent graph exceeds the configured threshold.
let private analyzeCallable (ctx: AnalysisContext) (callable: CallableView) =
    let complexity = complexityOfCallable ctx.Language callable

    if complexity > ctx.Options.Cyclomatic.MediumThreshold then
        let pos = ctx.Positions.toPosition (nodeStartIndex callable.Anchor)

        let severity =
            if complexity > ctx.Options.Cyclomatic.HighThreshold then
                High
            else
                Medium

        [
            {
                Line = pos.Line
                Column = pos.Column
                Type = Complexity
                Severity = severity
                Message = sprintf "High cyclomatic complexity: %d. Consider breaking down this function." complexity
                Hotspots = findCyclomaticHotspots ctx.Language ctx.Positions callable.Body 0 RootCallable
            }
        ]
    else
        []

/// Report every named or anonymous callable as an independent cyclomatic graph.
let analyzeFunctionComplexity (ctx: AnalysisContext) : AnalysisContext =
    /// Report this node's callable views before recursively discovering callables in its children.
    let rec traverse (node: Node) : EnergyViolation list =
        let ownViolations =
            ctx.Language.GetCallableViews node |> List.collect (analyzeCallable ctx)

        // decision: a callable reports before the callables nested in it, and siblings report left to
        // right, so findings follow source order.
        ownViolations @ (nodeChildren node |> List.collect traverse)

    let findings = traverse ctx.Tree
    addViolations findings ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Detector =
    {
        Name = "cyclomatic"
        IsEnabled = fun options -> options.Cyclomatic.Enabled
        Run = analyzeFunctionComplexity
    }
