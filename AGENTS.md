# AGENTS.md

## Project overview

Energy State Analyzer is a VS Code extension and CLI that analyze Python, F#, TypeScript, Kotlin,
C++, C#, Erlang, and Rust through `web-tree-sitter` grammars in `grammars/`. Product source is F# and is compiled
by Fable 5 to JavaScript before webpack packages the extension and CLI.

See `energy-state.md` for the original design rationale and `docs/architecture.md` for the
current architecture and build graph.

## Build commands

Prefer `Justfile` recipes:

```bash
just install       # npm install
just fable         # F# -> Fable JavaScript in fable-out/
just build         # Fable + webpack development bundles
just watch         # Fable and webpack watchers
just lint          # Fantomas check over F# source and tests
just format        # Format F# source and tests
just format-check  # CI formatting check
just md-lint       # Check markdown formatting (CI check)
just analyze       # Build, then run the native analyzer against src/ or supplied paths
just fsharp-analyze# fsharp-analyzers (G-Research rules) over .fsproj; emits SARIF
just test          # Fable Scriptorium suite under Node (all suites; needs `npm run modules`)
just parity        # Check the native analyzer against parity/golden/, over all fixtures
just parity-bless  # Rebuild the native analyzer and rewrite parity/golden/ from it
just tree-parity   # Compare native grammar parse trees with the bundled WebAssembly grammars
just fsharp-parity # Check the F# analyzer against the same golden files, while it exists
just reference-parity # Compare the native analyzer with the reference run for run, on this platform
just wasm-parity  # Build the WebAssembly modules and check them against the native analyzer
just rust-check    # cargo fmt --check, clippy, and tests for the Rust workspace
just pack          # Production bundles + .vsix
just clean         # Generated outputs and packages
```

Fable commands use `--lang javascript --noCache`. Fable emits ESM, so test output receives a
`{"type":"module"}` shim. Webpack consumes those ESM files and preserves the public CommonJS
contracts: `dist/extension.js`, `dist/cli.js`, and the CLI shebang.

Press `F5` to launch an Extension Development Host; `.vscode/tasks.json` runs the Fable and
webpack watch pipeline. Run `npm run modules` once first: the extension analyzes through the
modules in `modules/`, which `npm run compile` does not build.

## Architecture

Code-quality parameters such as function and import counts are enforced by the analyzer, not by hand-written limits here — the analyzer is authoritative on them, so AGENTS.md does not set those numbers. If the analyzer flags a file, fix it (or challenge the analyzer if you believe its verdict is wrong); otherwise treat its output as final. `src/EnergyState.fsproj` has
`EnableDefaultCompileItems=false` behavior, so add every new `.fs` file explicitly in dependency
order.

- **`src/Core/`**: host-independent synchronous detector pipeline, tree-sitter facade,
  suppression, scanning, and report rendering. `Analyze.fs` is the one detector composition
  point shared by extension and CLI.
- **`src/Languages/`**: grammar-specific `LanguageAdapter` records for the eight supported
  analyzed languages.
- **`src/Extension/`**: VS Code Fable facade, configuration boundary, grammar cache, analysis
  orchestration, editor/Problems presentation, and `Extension.fs` composition root. The narrow
  VS Code bindings (`Host`, `Document`, `Workspace`, `Presentation`, `Diagnostics`,
  `DiagnosticValues`, `Identity`) live in the `src/Extension/Vscode/` subfolder with their
  `Vscode*` prefix dropped from both path and module name. `DecorationModel.fs`,
  `DiagnosticModel.fs`, and `ConfigurationValues.fs` remain pure and have direct Scriptorium
  coverage.
- **`src/Cli*.fs` and `cli/Main.fs`**: CLI argument parsing, modes, runtime, narrow Node
  bindings, and Fable entry point. Scan, legacy single-file, `--report`, `--base-ref`, and
  thresholds share the Core pipeline.
- **`tests/`**: F# Scriptorium suites. `src/test/fixtures/` is retained only as multi-language
  analyzer input, including `.ts` and `.cpp` fixtures; it is not product or test implementation
  source in those languages.

### Detector fixture parity

Put realistic, multi-function analyzer examples under `src/test/fixtures/<language>/`. For every
detector supported by multiple languages, add named positive and negative scenarios to
`tests/DetectorFixtureMatrixTests.fs`; the matrix runs the complete registered pipeline and makes
the cross-language contract readable in CI. State an unsupported language semantic explicitly as a
clean limitation case rather than silently omitting it. Keep detector-specific tests for thresholds,
configuration, and grammar edge cases alongside the detector's existing suite.

The extension composition root owns lifecycle state, grammar caches, decorations, diagnostics,
commands, and editor/document/configuration event subscriptions. Presentation never leaks into
`Core/`; `Core/TreeSitter.fs` is the only web-tree-sitter facade.

`EnergyViolation` is the DU/record model in `src/Core/Violation.fs`. Add a new detector by adding
its `Detector` to `Core/Analyze.fs`, and add a `ViolationType` case plus special presentation
mapping only when required.

### Docstrings and Agent Decision Comments

F# doc comments follow one rule so tooltips work and design intent survives review: **a comment
block that leads a type, function, or method must start with plain prose describing what it does,
then a blank line, then any annotation directives.** Inline decisions inside a function body stay as
bare annotations.

- Use `///` for the doc comment of every top-level definition (type, value binding, member). F#
  only treats a contiguous run that *starts* with `///` as documentation; a prose line without the
  marker is parsed as code and breaks compilation — this is the most common mistake.
- Use plain `//` for inline body comments, record-field notes, module-level paragraphs that precede
  `open`, and section dividers. These are not definition docs and must not start with `///`.
- Never mix markers in one block: every line of a `///` doc comment starts with `///`; every line
  of an inline `//` note starts with `//`. A two-slash line inside a `///` run is invalid F#.

```fsharp
/// Summarize one file's violations into a weighted score, severity counts, and per-type breakdown.
///
/// invariant: weights 1/4/9 are the published report/diff continuity metric; only structured
/// severity contributes, never numbers embedded in detector messages.
let summarizeFile result = ...

// decision: use the safe Node binding so a missing file reports instead of throwing.
```

When adding or editing a definition that carries an Agent Decision Comment (see the `adc` skill),
lead with the prose summary first, then the annotations — do not start the block with
`decision:`/`invariant:`/`tradeoff:`/`assumption:`. Prose states **what** the definition does for
its callers; directives constrain **how** it may be implemented and changed. Neither describes how
the code works.

### Output parity

`parity/golden/` pins what the analyzer prints for every fixture, in every report format. The
files are recorded from the native analyzer (`crates/esa-cli`); CI fails when it, or the F# analyzer
while that exists, prints anything else. The harness is the Rust crate `crates/esa-parity`, and
[`parity/README.md`](parity/README.md) describes the cases and golden layout. A change that alters
findings, messages, scores, or report layout must run `just parity-bless` and commit the updated
golden files; review that diff, because it is the complete list of what the change does to output.
A new fixture needs the same step. The golden files are also the acceptance test for another
implementation of the analyzer, so do not edit them by hand.

### Native grammars

`crates/esa-grammars` holds the same grammars as `grammars/*.wasm`, as native Rust crates, for a
native implementation of the analyzer. Its contract is that a parse yields the tree and positions
`web-tree-sitter` yields for the same text; `just tree-parity` and CI check this over every source
file and over broken variants of every fixture. Two rules follow:

- **A grammar or runtime version changes on both sides at once.** Update the `.wasm` file and its
  `NOTICE.md`, the matching `=` pin in `crates/esa-grammars/Cargo.toml`, and `web-tree-sitter`
  together with the `tree-sitter` pin, then run `just tree-parity` and `just parity-bless`.
- **A new file suffix goes in both tables:** `suffixToLanguageId` in `src/Languages/Registry.fs` and
  `SUFFIXES` in `crates/esa-grammars/src/grammar.rs`. A Rust test fails when they differ.

Native code must parse through `ParsedSource::parse`, which hands the text to the parser as UTF-16.
With UTF-8 input the native parser recovers from syntax errors differently from the reference.

### Native analyzer

`crates/esa-core` (analysis, no I/O) and `crates/esa-cli` (the `esa` binary) are a Rust port of
`src/Core`, `src/Languages`, and the CLI: every rule, language, report format, and flag. It is the
product: the extension runs it as WebAssembly modules and the npm command runs it natively or as
WebAssembly. The F# analyzer is kept for now as a second implementation that must print the same.

- **Port by reading the F# source's prose and directives**, then prove the result with
  `just parity`. Carry each `decision:`/`invariant:` into the Rust doc comment it governs.
- **Nothing is skipped silently.** If the reference gains a flag, configuration key, report format,
  rule, or language before the port has it, the port refuses it by name (exit code `2`), so a
  native run never reports a file as clean without having analyzed it.
- **Paths follow the platform.** A reported path uses the platform's separator, as the
  reference's does; `.esaignore` patterns are matched against the slash-separated form. Go through
  `crates/esa-cli/src/paths.rs`, and do not split a path on `/` elsewhere in `esa-cli`.
- **One version.** The crates take the workspace version in `Cargo.toml`, which equals the version
  in `package.json`; a test in `crates/esa-cli` fails when they differ. Release tooling updates
  both (`RELEASING.md`).
- **One folder per language.** A language's adapter lives in `crates/esa-core/src/languages/<language>/`,
  with `mod.rs` holding the adapter and its other files named by what they cover (`literals.rs`,
  `structure.rs`), without a language prefix. What several languages share stays directly in `languages/`.
- **Release binaries.** `.github/workflows/native-binaries.yml` builds `esa` with the `dist` profile
  for Linux, macOS, and Windows on x86-64 and ARM64, and `crates/esa-cli/pack-binary.sh` tries and
  packs each. It runs after a release, and on pull requests that change either file. The Linux
  binaries are built in the manylinux_2_28 image and need glibc 2.28.
- **npm packages.** The npm command is `npm/cli.js`: it runs the native analyzer from the
  platform package (`energy-state-analyzer-<os>-<cpu>`) when one is installed, and otherwise the
  same command line built for WASI (`npm/esa.wasm`, built by `npm/build-wasm.sh`, run by
  `npm/wasm.js`). WASI has no working directory and no processes, so the launcher passes the
  directory in `PWD` and runs `git` for the module; `crates/esa-cli/src/host.rs` is the only
  place the command line asks for either. `just wasi-parity` checks that build against the
  golden files and the reference, and CI installs the package on Alpine (`npm/check-musl.sh`). `npm/build-packages.mjs` builds the platform packages from the release archives,
  `npm/publish-packages.sh` publishes them, and `npm/check-packages.sh` installs and tries them.
  The platform packages are optional dependencies added at release, never committed
  (`RELEASING.md`). Development and the parity harness call `target/release/esa` directly.
- A change to analyzer behavior is made in both analyzers while the F# one exists, and recorded
  with `just parity-bless`; `just fsharp-parity` and `just reference-parity` then show that the two
  still agree. The golden files are never edited by hand.

### WebAssembly modules

`crates/esa-wasm` builds the core as WebAssembly modules for a JavaScript host: one module per
language, each holding the core and one grammar, so a host loads only the languages it meets.
The extension analyzes through them; its host code (settings, decorations, diagnostics) stays F#.

- `npm run modules` builds them and copies them to `modules/`, where the extension loads them;
  `npm run package` runs it, so a release needs the Rust target and clang. `just wasm` builds them
  into `target/wasm-modules/` only; `just wasm-parity` checks them against the
  native analyzer on every fixture. Built modules are never committed.
- **Each language is a cargo feature** of `esa-grammars`, `esa-core`, and `esa-wasm`, all on by
  default. A new language needs its feature in all three and in `build-modules.sh`.
- The host interface is JSON over four exported functions: `crates/esa-wasm/src/request.rs`
  defines the documents and `abi.rs` the memory rules.
- CI builds the modules only when their inputs change (`.github/workflows/wasm.yml`), not for
  every pull request.

## Build and packaging

`npm run fable` writes generated JavaScript and `fable_modules` to ignored `fable-out/`. It first
compiles the library project for the extension entry, then the CLI project for `Main.js`.
`webpack.config.js` consumes only generated `.js`, treats `vscode` as an external, bundles
`web-tree-sitter` into the CLI only, copies its WASM, and emits the fixed output names. The
extension bundle holds no parser and no analyzer: of `Core/` it uses only paths, configuration,
the finding and report types, the directory scan, and SARIF rendering. Keep it that way; an `open`
of `Core/Analyze`, `Core/TreeSitter`, or `Languages/` in `src/Extension/` pulls the analyzer back in. Do not add `ts-loader`,
`tsconfig.json`, or TypeScript product tooling back.

The `.vsix` ships the extension bundle and the analysis modules; the npm package ships the CLI
bundle and the grammar WASMs. Neither ships the other's. Keep F#
sources, tests, `fable-out/`, `fable_modules/`, `bin/`, `obj/`, and maps excluded by ignore files.

## F# analyzers (fsharp-analyzers)

Beyond our own product analyzer, the repo runs the [fsharp-analyzers](https://g-research.github.io/fsharp-analyzers/) rule set over our written F#. CI does not run it; run it locally with `just fsharp-analyze [paths]`. It is wired through MSBuild:

- `Directory.Build.props` adds `FSharp.Analyzers.Build` (the `AnalyzeFSharpProject` target) and `G-Research.FSharp.Analyzers` (the rules), and sets `RunAnalyzers=false` so these external rules never fire during Fable transpilation — the check is driven only through the explicit target.
- `Directory.Build.targets` sets `FSharpAnalyzersOtherFlags` (`--analyzers-path`, `--code-root`, `--report`). The rule package version in that path (`GResearchAnalyzersVersion` in `Directory.Build.props`, currently `0.28.0`) must match the SDK the rules were built against; pair it with matching tooling versions in `.config/dotnet-tools.json` (`fsharp-analyzers`), or the CLI refuses to load the analyzer DLL on an SDK-version mismatch.
- `Directory.Build.*` are evaluated for every project, so their XML must be valid: **XML comments may not contain `--`** (write "the analyzers-path flag", not `--analyzers-path` inside a comment) — otherwise every project fails MSBuild evaluation and no SARIF is produced.
- The `fsharp-analyzers` dotnet tool (0.43.0) is restored by `dotnet tool restore`.

The check is **soft-gated**: the `AnalyzeFSharpProject` target ignores the CLI exit code, so findings never fail the build. It writes one SARIF report per project under `fsharp-analyzer-reports/`.

## Before committing or opening a PR

**Never commit directly to `main`.** Always create and work on a feature branch off `main`
(e.g. `fix/...`, `chore/...`, `ci/...`), open a PR from that branch targeting `main`, and never
force-push onto `main`. Keep `main` matching `origin/main`; if you accidentally commit to `main`,
reset it back to `origin/main` and carry the work on a feature branch instead. This keeps every
change reviewable through a PR and preserves ShipIt's release flow, which reads conventional
commit subjects from merged PRs.

Run `just format`, `just lint`, `just md-lint`, and `just analyze`. After changing F#, also run
`just test`, which needs `npm run modules` once. CI runs only the extension's suites
(`npm run test:extension`, and `npm run test:modules` where the modules are built), and not the
F# analyzer's tests or the Fantomas check. Triage every analyzer finding:

- **Real violation**: fix it.
- **Wrong implementation**: add a fixture and integration test, then fix the detector.
- **Wrong threshold**: adjust the detector/configuration threshold with a boundary test.
- **Legitimate exception**: use a reasoned `esa-ignore` directive; stale directives remain
  findings.

Do not suppress a finding merely to make a check pass. If a required cleanup is unrelated to the
behavior change, land it separately rather than mixing it into the behavioral change.

## Releasing and decision comments

ShipIt release automation is described in `RELEASING.md`. Use Conventional Commit subjects; do
not hand-edit generated changelog entries or package versions.

This repository uses Agent Decision Comments. Use the `adc` skill (specification:
<https://github.com/dbrattli/adc>) before modifying governed code, preserve active `decision:` and
`invariant:` comments, and add one for a non-obvious durable design choice.
