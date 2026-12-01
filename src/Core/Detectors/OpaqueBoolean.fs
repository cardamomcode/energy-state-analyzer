// # OpaqueBoolean
//
// Opaque-boolean analysis reports positional boolean literals that share a call with other arguments.
// Adapter hooks exclude named arguments, sole arguments, and syntax that is not a caller-supplied
// literal. Filename and Rust test-module policy skip intentional test code unless inclusion is enabled,
// and emitted advice remains low severity.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.OpaqueBoolean

open Energy.Core.TreeSitter
open Energy.Core.Violation
open Energy.Core.Position
open Energy.Core.LanguageAdapter
open Energy.Core.Context
open Energy.Core.Detectors.TestFile

/// Collect positional boolean literals that share a call with other arguments from an enabled source file.
///
/// decision: a sole boolean argument is not reported. It is still opaque for a callee such as
/// `configure(true)`, but syntax cannot tell that from `setVisible(true)` or `Ok(true)`, the callee is
/// often a dependency the caller cannot change, and naming the argument makes pervasive calls such as
/// C#'s `ConfigureAwait(false)` worse. A flag parameter in the project's own code is a declaration-side
/// concern.
let private analyzeEnabledOpaqueBooleans (ctx: AnalysisContext) : AnalysisContext =
    /// Collect direct positional boolean literals while pruning excluded Rust test modules, then
    /// recurse in source order.
    let rec walk node =
        if
            not ctx.Options.OpaqueBoolean.IncludeTestFiles
            && isRustTestModule ctx.Language node
        then
            []
        else
            let own =
                if
                    ctx.Language.IsBooleanLiteral node
                    && ctx.Language.IsPositionalCallArgument node
                    && not (ctx.Language.IsSoleCallArgument node)
                then
                    let position = ctx.Positions.toPosition (nodeStartIndex node)

                    [
                        {
                            Line = position.Line
                            Column = position.Column
                            Type = OpaqueBoolean
                            Severity = Low
                            Message =
                                sprintf
                                    "Opaque boolean literal: a bare '%s' passed positionally among other arguments tells the reader nothing without checking the callee's signature. %s — or better, split into two clearly named functions (e.g. enableX()/disableX()) or use an enum."
                                    (nodeText node)
                                    ctx.Language.BooleanLabelAdvice
                            Hotspots = []
                        }
                    ]
                else
                    []

            own @ (nodeChildren node |> List.collect walk)

    let findings = walk ctx.Tree
    addViolations findings ctx

/// Skip intentional test literals unless the host explicitly includes test-file findings. The pipeline
/// decides whether the detector runs at all through `IsEnabled`.
///
/// decision: test assertions routinely pass expected true/false values positionally, so this
/// detector shares the magic detectors' test-file exemption and opt-in policy.
let analyzeOpaqueBooleanLiteral (ctx: AnalysisContext) : AnalysisContext =
    if not ctx.Options.OpaqueBoolean.IncludeTestFiles && isTestFile ctx.FileName then
        ctx
    else
        analyzeEnabledOpaqueBooleans ctx

/// Register opaque boolean detection in the shared pipeline.
let detector: Detector =
    {
        Name = "opaqueBoolean"
        IsEnabled = fun options -> options.OpaqueBoolean.Enabled
        Run = analyzeOpaqueBooleanLiteral
    }
