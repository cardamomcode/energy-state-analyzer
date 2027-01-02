// # Main
//
// This executable registers the Scriptorium suites for Node: the extension's own code and the shared
// files it uses. The runner controls the final process status.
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
/// The suites that cover the extension's own code and the shared files it uses, and need nothing
/// built beforehand.
let private extensionSuites =
    [
        ConfigTests.tests
        EsaignoreTests.tests
        ScanTests.tests
        ReportTests.tests
        ExtensionPresentationTests.tests
        GrammarTests.tests
        ModuleReportTests.tests
        HotspotsModelTests.tests
        RuleFocusTests.tests
        HighEnergyFilesModelTests.tests
        TreeChangesTests.tests
        FolderReadingTests.tests
        DuplicatesModelTests.tests
        DuplicatesPaceTests.tests
        ScopeTests.tests
        HotspotsScopeTests.tests
        HotspotsHistoryTests.tests
        SkippedRowsTests.tests
        DebounceTests.tests
    ]

/// The suites that need the analysis modules built into `modules/`.
let private moduleSuites =
    [
        AnalysisModuleTests.tests
        WorkspaceScanTests.tests
        DuplicatesCompareTests.tests
    ]

/// Run the suites the first argument names: `extension` or `modules`. Without an argument every suite
/// runs.
///
/// decision: an unknown name fails the run. Running nothing and reporting success would hide a misspelled
/// suite in CI.
[<EntryPoint>]
let main arguments =
    let suites =
        match List.ofArray arguments with
        | [] -> extensionSuites @ moduleSuites
        | [ "extension" ] -> extensionSuites
        | [ "modules" ] -> moduleSuites
        | other -> failwith ("Unknown test suite: " + String.concat " " other)

    runTests [ testSequenced ("Energy State Analyzer", suites) ]
