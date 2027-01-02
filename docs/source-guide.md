# Reading the source

Energy State Analyzer turns source syntax into maintainability findings in a VS Code
extension and a CLI. Both run the same analyzer, the Rust workspace in `crates/`, with the
same rules and project thresholds. Grammar adapters describe syntax; they do not run a
compiler, resolve symbols, or prove a suggested refactoring correct.

Read the file introductions, definition documentation, and decision comments together.
Narrative describes current behavior; ADCs preserve deliberate choices, invariants,
external assumptions, and accepted costs. The [architecture](architecture.md) describes
build boundaries, and the [ADC specification](https://github.com/dbrattli/adc) defines the annotation
syntax. Rust files carry them in `//!` and `///` comments, F# files in `//` and `///` comments.

## Follow a document

1. The [command line](../crates/esa-cli/src/main.rs) parses [arguments](../crates/esa-cli/src/args.rs),
   resolves [configuration](../crates/esa-cli/src/config.rs), and dispatches a
   [scan](../crates/esa-cli/src/scan.rs) or a [revision comparison](../crates/esa-cli/src/diff.rs).
   [host.rs](../crates/esa-cli/src/host.rs) is the only place it asks for the working directory
   or runs `git`, so the same program also builds for WASI.
2. [Extension](../src/Extension/Extension.fs) owns editor events, commands, caches, and
   presentation resources. [Analysis](../src/Extension/Analysis.fs) reads current document
   text and folder policy, and [ModuleAnalysis](../src/Extension/ModuleAnalysis.fs) sends it
   to the language's analysis module ([request.rs](../crates/esa-wasm/src/request.rs)). Pending
   module loads are shared, and stale document or activation identities are checked before
   results are displayed.
3. [analyze.rs](../crates/esa-core/src/analyze.rs) parses the text, runs the detectors in
   `crates/esa-core/src/detectors/`, leads with the
   [syntax-error](../crates/esa-core/src/syntax_errors.rs) finding when the tree contains parser
   errors, and applies [suppressions](../crates/esa-core/src/suppressions.rs) once to the
   complete result. The result is either detached findings or an error, never partial findings.
4. [violation.rs](../crates/esa-core/src/violation.rs) and [rule.rs](../crates/esa-core/src/rule.rs)
   define the result and the stable public rule identities; `crates/esa-core/src/report/` renders
   the report formats.
5. In the editor, [Violation](../src/Core/Violation.fs) is the same model on the F# side.
   [Decorations](../src/Extension/Decorations.fs) and
   [diagnostics](../src/Extension/Diagnostics.fs) convert pure presentation specifications
   to host objects.

## Read the boundaries

| Boundary | Responsibility and limits |
| --- | --- |
| [esa-grammars](../crates/esa-grammars/src/lib.rs) | File suffix to grammar, parsing, and positions; the only code that calls tree-sitter's parser. |
| [Language adapters](../crates/esa-core/src/languages/mod.rs) | Callable roles, branches, imports, recovery regions, and literal exemptions for each language. |
| [Language server](../crates/esa-cli/src/lsp/mod.rs) | The command line as a server of the Language Server Protocol (`--lsp`): message framing, file addresses, the findings of one open document, and their form as diagnostics. |
| [Analysis modules](../crates/esa-wasm/src/abi.rs) | The JSON interface and memory rules between the core and a JavaScript host. |
| [npm launcher](../npm/cli.js) | Chooses the native analyzer or the WASI build; [wasm.js](../npm/wasm.js) supplies the working directory and `git` to the latter. |
| [Config](../src/Core/Config.fs) | Finds the project file for the extension and reads it laid over the files it extends; the analysis module applies the values. [ConfigSchema](../src/Core/ConfigSchema.fs) rejects unknown keys and wrongly typed values. |
| [SupportedFiles](../src/Core/SupportedFiles.fs) | Longest matching filename suffixes and the language each names, for the extension's scan. |
| [Scan](../src/Core/Scan.fs) | Supported files, ignore patterns, limited wildcards, and deterministic path ordering, for the extension's SARIF export. |
| [NodeInterop](../src/Core/NodeInterop.fs) | Selected throwing Node operations converted to typed results; no rollback guarantee. |
| [Hotspots view](../src/Extension/Hotspots/View.fs) | The Hotspots view and Explorer badges: [Reading](../src/Extension/Hotspots/Reading.fs) scans the files with enough churn ([WorkspaceScan](../src/Extension/WorkspaceScan.fs), tolerant and cached), runs `git` ([History](../src/Extension/Hotspots/History.fs)) and has the grammar-less module in [esa-wasm](../crates/esa-wasm/src/hotspots.rs) rank; [Requests](../src/Extension/Hotspots/Requests.fs), [Exchange](../src/Extension/Hotspots/Exchange.fs) and [Model](../src/Extension/Hotspots/Model.fs) are pure. |
| [High Energy Files view](../src/Extension/HighEnergyFiles/View.fs) | Files by additive score, a large folder scoped by the open files ([Model](../src/Extension/HighEnergyFiles/Model.fs)); scans only while in sight. Both side-bar views share their [rows](../src/Extension/Tree/Rows.fs), [tree items](../src/Extension/Tree/Items.fs), [reading of folders](../src/Extension/Tree/FolderReading.fs), [refresh triggers](../src/Extension/Tree/Triggers.fs), and cache of scans. |
| [Rule focus](../src/Extension/RuleFocus/Command.fs) | The rules whose findings the editor and the High Energy Files view show for now ([Model](../src/Extension/RuleFocus/Model.fs), pure): its commands, the workspace state it is kept in, and its status bar entry. It narrows what is shown, never what is analyzed or exported. |
| [Duplicates view](../src/Extension/Duplicates/View.fs) | Code written in several places, the most repeated first. [Compare](../src/Extension/Duplicates/Compare.fs) reads the files in scope and has the module of each language compare its own ([duplicates.rs](../crates/esa-wasm/src/duplicates.rs), the comparison `--duplicates` runs); [Requests](../src/Extension/Duplicates/Requests.fs), [Exchange](../src/Extension/Duplicates/Exchange.fs), [Model](../src/Extension/Duplicates/Model.fs) and [Pace](../src/Extension/Duplicates/Pace.fs) are pure. Nothing is kept between readings, so a slow comparison is repeated only on request. |
| [SARIF export](../src/Extension/SarifExport.fs) | Disk-based workspace scan followed by report writing; writes are not atomic. |
| [Parity harness](../parity/README.md) | Recorded output for every fixture and for a set of command lines; the acceptance test for any change to the analyzer. |

## Build metadata and excluded inputs

[Cargo.toml](../Cargo.toml) lists the crates and their shared version, which equals the
version in [package.json](../package.json). `package.json` owns npm scripts, extension
contributions, and published entry paths. [webpack.config.js](../webpack.config.js) packages
Fable's output into the CommonJS extension bundle. [EnergyState.fsproj](../src/EnergyState.fsproj)
lists F# files in dependency order; the [test project](../tests/EnergyState.Tests.fsproj) selects
the test entry point. These files and the [Justfile](../Justfile) are the source of truth for
generated output. JSON manifests and settings remain data; their ownership is explained here
instead of adding invalid JSON comments.

Analyzer input fixtures under `src/test/fixtures/`, `tests/scan-fixtures/`, and
`parity/duplicates/` are not annotated. Fixture text is behaviorally significant: adding comments can change line ranges and
deliberately measured source shapes.

## Source inventory

The links below are the authored F# files. The Rust crates are read from each crate's `lib.rs`
or `main.rs`, whose leading comment gives its reading path. Local
function documentation explains contracts; nearby inline comments explain significant
closures and grammar-hook decisions. Named test cases specify the scenario and expected
outcome, with helper contracts beside their definitions.

### src/Core

- [AnalysisError.fs](../src/Core/AnalysisError.fs)
- [Config.fs](../src/Core/Config.fs)
- [ConfigSchema.fs](../src/Core/ConfigSchema.fs)
- [Esaignore.fs](../src/Core/Esaignore.fs)
- [FsPath.fs](../src/Core/FsPath.fs)
- [NodeInterop.fs](../src/Core/NodeInterop.fs)
- [Paths.fs](../src/Core/Paths.fs)
- [Report.fs](../src/Core/Report.fs)
- [ReportSarif.fs](../src/Core/ReportSarif.fs)
- [Scan.fs](../src/Core/Scan.fs)
- [SupportedFiles.fs](../src/Core/SupportedFiles.fs)
- [Violation.fs](../src/Core/Violation.fs)

### src/Extension

- [Analysis.fs](../src/Extension/Analysis.fs)
- [Configuration.fs](../src/Extension/Configuration.fs)
- [ConfigurationValues.fs](../src/Extension/ConfigurationValues.fs)
- [Debounce.fs](../src/Extension/Debounce.fs)
- [DecorationModel.fs](../src/Extension/DecorationModel.fs)
- [Decorations.fs](../src/Extension/Decorations.fs)
- [DiagnosticModel.fs](../src/Extension/DiagnosticModel.fs)
- [Diagnostics.fs](../src/Extension/Diagnostics.fs)
- [EditorScan.fs](../src/Extension/EditorScan.fs)
- [Extension.fs](../src/Extension/Extension.fs)
- [Grammar.fs](../src/Extension/Grammar.fs)
- [LoadedLanguage.fs](../src/Extension/LoadedLanguage.fs)
- [ModuleAnalysis.fs](../src/Extension/ModuleAnalysis.fs)
- [ModuleReport.fs](../src/Extension/ModuleReport.fs)
- [SarifExport.fs](../src/Extension/SarifExport.fs)
- [WorkspaceAnalysis.fs](../src/Extension/WorkspaceAnalysis.fs)
- [WorkspaceScan.fs](../src/Extension/WorkspaceScan.fs)

### src/Extension/Hotspots

- [Exchange.fs](../src/Extension/Hotspots/Exchange.fs)
- [History.fs](../src/Extension/Hotspots/History.fs)
- [Model.fs](../src/Extension/Hotspots/Model.fs)
- [Providers.fs](../src/Extension/Hotspots/Providers.fs)
- [Reading.fs](../src/Extension/Hotspots/Reading.fs)
- [Requests.fs](../src/Extension/Hotspots/Requests.fs)
- [View.fs](../src/Extension/Hotspots/View.fs)

### src/Extension/Tree

- [Changes.fs](../src/Extension/Tree/Changes.fs)
- [Items.fs](../src/Extension/Tree/Items.fs)
- [Rows.fs](../src/Extension/Tree/Rows.fs)
- [FolderReading.fs](../src/Extension/Tree/FolderReading.fs)
- [Triggers.fs](../src/Extension/Tree/Triggers.fs)

### src/Extension/Scoping

- [Scope.fs](../src/Extension/Scoping/Scope.fs)
- [Cover.fs](../src/Extension/Scoping/Cover.fs)
- [Editor.fs](../src/Extension/Scoping/Editor.fs)
- [Generated.fs](../src/Extension/Scoping/Generated.fs)
- [Selection.fs](../src/Extension/Scoping/Selection.fs)

### src/Extension/HighEnergyFiles

- [Model.fs](../src/Extension/HighEnergyFiles/Model.fs)
- [Reading.fs](../src/Extension/HighEnergyFiles/Reading.fs)
- [View.fs](../src/Extension/HighEnergyFiles/View.fs)

### src/Extension/RuleFocus

- [Model.fs](../src/Extension/RuleFocus/Model.fs)
- [Command.fs](../src/Extension/RuleFocus/Command.fs)

### src/Extension/Duplicates

- [Requests.fs](../src/Extension/Duplicates/Requests.fs)
- [Exchange.fs](../src/Extension/Duplicates/Exchange.fs)
- [Model.fs](../src/Extension/Duplicates/Model.fs)
- [Pace.fs](../src/Extension/Duplicates/Pace.fs)
- [Compare.fs](../src/Extension/Duplicates/Compare.fs)
- [Reading.fs](../src/Extension/Duplicates/Reading.fs)
- [View.fs](../src/Extension/Duplicates/View.fs)

### src/Extension/Vscode

- [DiagnosticValues.fs](../src/Extension/Vscode/DiagnosticValues.fs)
- [Diagnostics.fs](../src/Extension/Vscode/Diagnostics.fs)
- [Document.fs](../src/Extension/Vscode/Document.fs)
- [Host.fs](../src/Extension/Vscode/Host.fs)
- [Identity.fs](../src/Extension/Vscode/Identity.fs)
- [Presentation.fs](../src/Extension/Vscode/Presentation.fs)
- [Prompt.fs](../src/Extension/Vscode/Prompt.fs)
- [Session.fs](../src/Extension/Vscode/Session.fs)
- [Views.fs](../src/Extension/Vscode/Views.fs)
- [Workspace.fs](../src/Extension/Vscode/Workspace.fs)

### tests

- [AnalysisModuleTests.fs](../tests/AnalysisModuleTests.fs)
- [ConfigTests.fs](../tests/ConfigTests.fs)
- [DebounceTests.fs](../tests/DebounceTests.fs)
- [EsaignoreTests.fs](../tests/EsaignoreTests.fs)
- [ExtensionPresentationTests.fs](../tests/ExtensionPresentationTests.fs)
- [GrammarTests.fs](../tests/GrammarTests.fs)
- [Helpers.fs](../tests/Helpers.fs)
- [HotspotsModelTests.fs](../tests/HotspotsModelTests.fs)
- [Main.fs](../tests/Main.fs)
- [ModuleReportTests.fs](../tests/ModuleReportTests.fs)
- [ReportTests.fs](../tests/ReportTests.fs)
- [ScanTests.fs](../tests/ScanTests.fs)
- [SkippedRowsTests.fs](../tests/SkippedRowsTests.fs)
- [WorkspaceScanTests.fs](../tests/WorkspaceScanTests.fs)
- [HighEnergyFilesModelTests.fs](../tests/HighEnergyFilesModelTests.fs)
- [ScopeTests.fs](../tests/ScopeTests.fs)
- [HotspotsScopeTests.fs](../tests/HotspotsScopeTests.fs)
- [HotspotsHistoryTests.fs](../tests/HotspotsHistoryTests.fs)
- [DuplicatesModelTests.fs](../tests/DuplicatesModelTests.fs)
- [DuplicatesPaceTests.fs](../tests/DuplicatesPaceTests.fs)
- [DuplicatesCompareTests.fs](../tests/DuplicatesCompareTests.fs)
- [RuleFocusTests.fs](../tests/RuleFocusTests.fs)
- [TreeChangesTests.fs](../tests/TreeChangesTests.fs)
