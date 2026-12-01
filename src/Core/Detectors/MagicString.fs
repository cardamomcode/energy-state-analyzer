// # MagicString
//
// Decision-string analysis counts exact string content at the decision points MagicStringDecisionPoints.fs
// recognizes: comparisons, membership, indexing, `.get` key lookups, and match/switch case patterns.
// Standalone, formatted, short, allowlisted, and excluded test strings do not contribute. Eligible
// occurrences are grouped across the file; a group meeting the configured count emits one low finding at
// its first occurrence.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.MagicString


open Energy.Core.TreeSitter
open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.Context
open Energy.Core.Detectors.TestFile
open Energy.Core.Detectors.MagicStringDecisionPoints

/// Remove the surrounding quote characters from a string literal's text.
///
/// decision: magic-string options live in Core.Config as the single source of truth; this detector
/// reads them from ctx.Options so it no longer re-exports a module-level copy.

let private stripQuotes (text: string) =
    if text.Length >= 2 then
        text.Substring(1, text.Length - 2)
    else
        text

/// Treat a literal directly under an expression statement as standalone string content, excluding it from
/// decision-string candidates.
let private isDocstring (language: LanguageAdapter) (node: Node) =
    nodeParent node
    |> Option.exists (fun parent -> language.NodeTypes.ExpressionStatement |> Option.exists ((=) (nodeType parent)))

/// Select a string used in equality, membership, indexing, a `get` key lookup, or a case pattern, excluding
/// standalone, formatted, allowlisted, and one-character values. Return at most one node/content pair.
let private decisionStringCandidate (ctx: AnalysisContext) (node: Node) : (Node * string) list =
    let isLiteral =
        ctx.Language.NodeTypes.StringLiteral |> Option.exists ((=) (nodeType node))

    if not isLiteral then
        []
    else
        let content = stripQuotes (nodeText node)

        let isDecisionPoint = isDecisionPoint ctx.Language node content

        let isExempt =
            isDocstring ctx.Language node
            || ctx.Language.IsFormattedOrInterpolatedString node
            || List.contains content ctx.Options.MagicString.Allowlist
            || content.Length <= 1

        if isDecisionPoint && not isExempt then
            [ node, content ]
        else
            []

/// Collect eligible decision strings outside excluded Rust test modules, group by exact content, and report
/// groups meeting MinDuplicates. Each low finding anchors at the group's first occurrence and reports its
/// count.
let private analyzeEnabledMagicStrings (ctx: AnalysisContext) : AnalysisContext =
    /// Collect this node's eligible decision string and descendant candidates, pruning excluded Rust
    /// test modules.
    let rec traverse (node: Node) : (Node * string) list =
        if
            not ctx.Options.MagicString.IncludeTestFiles
            && isRustTestModule ctx.Language node
        then
            []
        else
            let ownCandidate = decisionStringCandidate ctx node
            ownCandidate @ (nodeChildren node |> List.collect traverse)

    let findings =
        traverse ctx.Tree
        |> List.groupBy snd
        |> List.choose (fun (content, group) ->
            if group.Length < ctx.Options.MagicString.MinDuplicates then
                None
            else
                let first, _ = List.head group
                let position = ctx.Positions.toPosition (nodeStartIndex first)

                Some
                    {
                        Line = position.Line
                        Column = position.Column
                        Type = Magic
                        Severity = Low
                        Message =
                            sprintf
                                "Magic string: \"%s\" is compared/keyed against directly %d time(s). Consider extracting to a named constant or enum."
                                content
                                group.Length
                        Hotspots = []
                    })

    addViolations findings ctx

/// Apply magic-string detection when the test-file policy allows this filename; skipped files preserve
/// the context unchanged. The pipeline decides whether the detector runs at all through `IsEnabled`.
let analyzeMagicStrings (ctx: AnalysisContext) : AnalysisContext =
    if not ctx.Options.MagicString.IncludeTestFiles && isTestFile ctx.FileName then
        ctx
    else
        analyzeEnabledMagicStrings ctx

/// Register this detector's stable internal name and context transformation for the shared pipeline;
/// Analyze controls stage ordering.
let detector: Detector =
    {
        Name = "magicString"
        IsEnabled = fun options -> options.MagicString.Enabled
        Run = analyzeMagicStrings
    }
