// # DetectorPipeline
//
// The detector registry composes independent context transformations in a fixed order. Each detector
// names the option that enables it and only enabled stages are composed. Context.addViolations
// accumulates findings in reverse order; Analyze.fs restores that order and performs suppression only
// after all enabled stages have run. Adding a stage here affects both hosts.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.DetectorPipeline

open Energy.Core.Context

/// The registered detectors in the order their stages run.
let private detectors: Detector list =
    [
        Detectors.PrimitiveObsession.detector
        Detectors.ParseDontValidate.detector
        Detectors.OpaqueBoolean.detector
        Detectors.LogicalControlFlow.detector
        Detectors.MatchOpportunity.detector
        Detectors.Inversion.detector
        Detectors.ErrorShadowing.detector
        Detectors.ParameterCount.detector
        Detectors.MagicString.detector
        Detectors.MagicNumber.detector
        Detectors.Coherence.detector
        Detectors.Cognitive.detector
        Detectors.Cyclomatic.detector
        Detectors.Nesting.detector
    ]

/// Run the enabled detector stages in their declared order, threading the shared immutable context.
/// Findings stay reversed until Analyze.runPipeline restores order and applies source suppressions.
///
/// decision: each detector transforms one immutable context, keeping the pipeline's data flow
/// explicit instead of encoding it in continuation handlers.
/// decision: a disabled detector is left out of the run instead of being called with a flag that
/// tells it to do nothing. Each detector's option is an independent toggle, not a master switch, so
/// leaving one out has no effect on the others.
/// invariant: violations accumulate in reverse order until Analyze reverses them before suppression.
let detectorPipeline (ctx: AnalysisContext) : AnalysisContext =
    detectors
    |> List.filter (fun detector -> detector.IsEnabled ctx.Options)
    |> List.fold (fun context detector -> detector.Run context) ctx
