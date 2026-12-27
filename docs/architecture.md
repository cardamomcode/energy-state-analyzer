# Architecture — Energy State Analyzer

The analyzer is a Rust workspace in `crates/`. The CLI runs it as a native program, or as
WebAssembly where no native package fits the machine. The VS Code extension runs it as WebAssembly
modules, one per language; the extension's own host code is F#, compiled with Fable 5 to
JavaScript and packaged by webpack.

## Reading path

The [source guide](source-guide.md) connects the file narratives, function contracts, and ADCs
and inventories the authored modules, tests, and build boundaries.

For the analyzer, start with [`analyze.rs`](../crates/esa-core/src/analyze.rs), which runs every
detector over one parsed file, then read one detector in `crates/esa-core/src/detectors/` with one
adapter in `crates/esa-core/src/languages/` to see how grammar facts enter detectors. For the
command line follow [`main.rs`](../crates/esa-cli/src/main.rs). For the extension follow
[Extension](../src/Extension/Extension.fs) → [Grammar](../src/Extension/Grammar.fs) →
[Analysis](../src/Extension/Analysis.fs): it sends each document to an analysis module
(`crates/esa-wasm`) and presents the findings that come back. The analyzer itself determines
code-quality thresholds; this guide sets none.

## Module map

| Area | Owns | State |
| --- | --- | --- |
| `crates/esa-grammars` | The tree-sitter grammars, file suffix to grammar, parsing and positions | No |
| `crates/esa-core` | Every rule, language adapter, suppression, configuration, and report format; no I/O | No |
| `crates/esa-cli` | The `esa` command: arguments, the directory scan, `.esaignore`, diff mode, the language server (`--lsp`), exit codes | No |
| `crates/esa-wasm` | The core as one WebAssembly module per language, with a JSON interface, and one without a grammar that ranks git history for the Hotspots view | No |
| `crates/esa-parity` | The harness that compares the analyzer's output with `parity/golden/` | Development only |
| `npm/` | The npm command's launcher, its WASI host, and the package build and check scripts | No |
| `editors/zed` | The Zed extension: finds or downloads `esa` and starts it with `--lsp` | No |
| `src/Core/` | What the extension shares: paths, configuration, finding and report types, scan, SARIF | No host state |
| `src/Extension/Vscode/` | Narrow Fable facade over VS Code | No |
| `src/Extension/Configuration*.fs` | VS Code settings, the project configuration document, and the switched-off checks | No |
| `src/Extension/Grammar.fs` | Loaded analysis-module cache, in-flight load cache | Cache supplied by root |
| `src/Extension/LoadedLanguage.fs` / `ModuleReport.fs` / `ModuleAnalysis.fs` | One analysis module, its JSON response, and analysis through it | No |
| `src/Extension/Analysis.fs` | Document analysis, `.esaignore`, and `includeFixtures` | No |
| `src/Extension/DecorationModel.fs` / `Decorations.fs` | Pure decoration range/heatmap calculations and VS Code rendering | No |
| `src/Extension/DiagnosticModel.fs` / `Diagnostics.fs` | Pure Problems mapping and VS Code diagnostic rendering | No |
| `src/Extension/Hotspots/` | The Hotspots view and Explorer badges: reading git history and the workspace, the module's JSON requests, and the pure rows and badges | Yes (the view's state) |
| `src/Extension/HighEnergyFiles/`, `src/Extension/Scoping/`, `src/Extension/Tree/` | The High Energy Files view, and what the side-bar views share: the files in scope, rows, tree items, and refresh triggers | Yes (the view's state) |
| `src/Extension/RuleFocus/` | The rule focus: the rules whose findings the editor and High Energy Files show, its commands, and its status bar entry | Yes (the focus, kept in workspace state) |
| `src/Extension/Duplicates/` | The Duplicates view: reading the files in scope, the JSON request each language's module compares them by, and the pure rows | Yes (the view's state) |
| `src/Extension/Extension.fs` | Activation, deactivation, lifecycle state, commands, events | Yes |
| `tests/` | F# Scriptorium suites for the extension and the shared files | Test-only |

## Analysis pipeline

`crates/esa-core` parses a file through `esa-grammars`, runs the detectors over the tree, and
applies suppressions last, so an `esa-ignore` directive can name any rule. A file whose tree holds
parser errors leads with a syntax-error finding. Findings leave the core as plain data; no syntax
tree crosses to a host.

A project's optional `.esaconfig.json` is resolved before analysis. A missing discovered file
means the built-in defaults; a selected file that cannot be read or parsed is an error. The CLI
applies only the flags given on top of those options, and checks its path arguments before
scanning.

The same core serves both hosts, so the CLI and the editor report the same findings for the same
text and settings. `just wasm-parity` checks this for every fixture.

## Extension presentation

The composition root owns per-activation module caches, decoration types, diagnostic collection,
and subscriptions. It refreshes the active editor after editor/document/configuration events (document edits wait
for a 250 ms pause in typing; the other triggers analyze at once),
recreates decoration types when colors change, clears ignored/unsupported documents, and verifies
the active document again after an async module load.
Concurrent requests share an in-flight module load; completion removes that task so a failed
load can be retried by the next request.

`DecorationModel.fs` keeps category-specific range selection and per-violation normalized
complexity heatmaps testable outside VS Code. `DiagnosticModel.fs` groups same-line findings into
one Problems entry, preserving severity ordering, tags, codes, and combined messages.

`EnergyViolation` in `src/Core/Violation.fs` uses F# discriminated unions for severity and type;
`ModuleReport.fs` builds them from the strings in a module's response (`low`, `medium`, `high`,
and the rule names).

## Build and packaging

`npm run fable` invokes Fable with `--lang javascript --noCache`, emitting ignored ESM into
`fable-out/`. `webpack.config.js` turns `fable-out/extension/Extension/Extension.js` into
`dist/extension.js` and keeps `vscode` external. The bundle contains neither a parser nor the
analyzer. The analysis modules are built by `npm run modules` into `modules/`, which is not
committed; `npm run package` builds them, `npm run compile` does not. There is no TypeScript
compiler or loader in the product build.

The npm package holds the launcher `npm/cli.js` and the command line built for WASI
(`npm/esa.wasm`). The native binaries are published as one package per platform, which npm
installs as an optional dependency (`RELEASING.md`).

File names are matched against a longest-first, case-insensitive suffix table, which is required
for compound C++ suffixes such as `.hpp.in` and keeps C, CUDA, and Objective-C++ outside the C++
adapter. `grammars/` keeps each grammar's provenance and license notice.
