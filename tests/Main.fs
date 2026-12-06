// # Main
//
// This executable registers the complete Scriptorium suite for Node. Shared grammar and fixture tasks
// allow concurrent asynchronous cases to reuse immutable parse data; the runner controls the final process
// status. DetectorFixtureMatrixTests.fs is the cross-language scenario catalogue, and TestUtils.fs owns
// its common harness.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.Main

open type Scriptorium.Quill.Runner
open type Scriptorium.Quill.Test

// JS/Node runner. On this target Quill cannot block, so `runTests` returns 0 immediately
// and chains `process.exit` onto the resolved promise itself — the value returned from here
// is ignored, and no wrapper script is needed. (Idiom from Fable.Giraffe test/js/Main.fs.)
/// Register all Scriptorium suites with the Node runner. The runner schedules asynchronous completion and
/// chooses the eventual process exit code; its immediate return is only startup status.
///
/// decision: the suites run one after another. Quill starts the async cases of a parallel list together
/// and times each from that moment, while analysis itself is synchronous, so in a fully parallel run a
/// test's 5-second timeout would also count every other suite's work ahead of it, and the whole suite
/// takes about that long on CI. Cases inside one suite still start together, so a single suite must
/// stay well under the timeout.
/// The suites that cover the extension's own code and need nothing built beforehand.
let private extensionSuites =
    [
        ConfigTests.tests
        ExtensionPresentationTests.tests
        GrammarTests.tests
        ModuleReportTests.tests
        DebounceTests.tests
    ]

/// The suite that needs the analysis modules built into `modules/`.
let private moduleSuites = [ AnalysisModuleTests.tests ]

/// The suites that cover the F# analyzer, which the CLI still ships.
let private analyzerSuites =
    [
        SpikeTests.tests
        CPlusPlusTests.tests
        CSharpTests.tests
        ErlangTests.tests
        RustTests.tests
        TsxTests.tests
        AnonymousCallableTests.tests
        NestingTests.tests
        NestingTests.gatingTests
        CyclomaticTests.tests
        CognitiveTests.tests
        CoherenceTests.tests
        MagicNumberTests.tests
        MagicStringTests.tests
        InversionTests.tests
        MatchOpportunityTests.tests
        LogicalControlFlowTests.tests
        OpaqueBooleanTests.tests
        ParseDontValidateTests.tests
        ParameterCountTests.tests
        ParameterCountTests.configOverrideTests
        PrimitiveObsessionTests.tests
        ErrorShadowingTests.tests
        RecoveryRuleTests.tests
        SuppressionsTests.tests
        EsaignoreTests.tests
        ScanTests.tests
        DetectorFixtureMatrixTests.tests
        ReportTests.tests
        ParsedAnalysisTests.tests
        SyntaxErrorTests.tests
        RuleSelectionTests.tests
    ]

/// Run the suites the first argument names: `extension`, `modules`, or `analyzer`. Without an argument
/// every suite runs.
///
/// decision: an unknown name fails the run. Running nothing and reporting success would hide a misspelled
/// suite in CI.
[<EntryPoint>]
let main arguments =
    let suites =
        match List.ofArray arguments with
        | [] -> analyzerSuites @ extensionSuites @ moduleSuites
        | [ "extension" ] -> extensionSuites
        | [ "modules" ] -> moduleSuites
        | [ "analyzer" ] -> analyzerSuites
        | other -> failwith ("Unknown test suite: " + String.concat " " other)

    runTests [ testSequenced ("Energy State Analyzer", suites) ]
