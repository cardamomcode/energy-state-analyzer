// # SyntaxErrors
//
// Detectors read whatever tree the parser recovered. When part of a file could not be parsed, the code
// inside the damaged region is invisible to them, and a report with no findings would look the same as a
// report for clean code. This module turns that condition into one finding at the first damaged location
// so an incomplete analysis is never presented as a clean one.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.SyntaxErrors

open Energy.Core.TreeSitter
open Energy.Core.Violation

/// Find the first node, in source order, where the parser gave up or inserted missing syntax.
///
/// invariant: only subtrees the parser marked as containing an error are visited, so a valid file costs
/// one property read on the root.
let rec private firstErrorNode (node: Node) : Node option =
    if nodeIsError node || nodeIsMissing node then
        Some node
    else
        nodeChildren node |> List.filter nodeHasError |> List.tryPick firstErrorNode

let private incompleteAnalysisMessage =
    "Syntax error: the parser could not read this file completely, starting here, so other findings may be missing. "
    + "Fix the syntax and re-run. If this code compiles, the bundled grammar does not support the construct: "
    + "add `esa-ignore: syntax-error` with a reason."

/// Report a file whose tree contains parser errors as one low-severity finding at the first of them.
///
/// decision: one finding per file, not one per error node. A single typo often produces a cascade of
/// recovery nodes, and the message a reader needs is "this file was not fully analyzed", not a parser log.
/// tradeoff: severity is Low, so a damaged file is visible in every report but does not change the CLI
/// exit code. The bundled grammars reject a small share of valid code (one Kotlin fixture in this
/// repository), and a blocking severity would fail CI on code the user cannot fix.
let syntaxErrorFindings (root: Node) : EnergyViolation list =
    if not (nodeHasError root) then
        []
    else
        let anchor = firstErrorNode root |> Option.defaultValue root

        [
            {
                Line = nodeStartRow anchor
                Column = nodeStartColumn anchor
                Type = SyntaxError
                Severity = Low
                Message = incompleteAnalysisMessage
                Hotspots = []
            }
        ]
