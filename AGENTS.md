# AGENTS.md

## Project overview

Energy State Analyzer is a VS Code extension and CLI that analyze Python, F#, TypeScript, Kotlin,
C++, C#, Erlang, and Rust with tree-sitter grammars. The analyzer is a Rust workspace in `crates/`:
the CLI runs it natively, and the extension runs it as WebAssembly modules. The extension's host
code is F#, compiled by Fable 5 to JavaScript and packaged by webpack.

See `energy-state.md` for the original design rationale and `docs/architecture.md` for the
current architecture and build graph.

## Build commands

Prefer `Justfile` recipes:

```bash
just install       # npm install
just fable         # F# -> Fable JavaScript in fable-out/
just build         # Fable + webpack development bundle of the extension
just watch         # Fable and webpack watchers
just lint          # Fantomas check over F# source and tests
just format        # Format F# source and tests
just format-check  # CI formatting check
just md-lint       # Check markdown formatting (CI check)
just analyze       # Build, then run the native analyzer against src/ or supplied paths
just fsharp-analyze# fsharp-analyzers (G-Research rules) over .fsproj; emits SARIF
just test          # Fable Scriptorium suite under Node (all suites; needs `npm run modules`)
just rust-check    # cargo fmt --check, clippy, and tests for the Rust workspace
just parity        # Check the native analyzer against parity/golden/, over all fixtures
just parity-bless  # Rebuild the native analyzer and rewrite parity/golden/ from it
just command-line-parity # Check standard error, exit codes, and path arguments against parity/command-line/
just wasm-parity   # Build the WebAssembly modules and check them against the native analyzer
just wasi-parity   # Build the CLI as WebAssembly and check it against the recorded output
just pack          # Production bundle + .vsix
just clean         # Generated outputs and packages
```

Fable commands use `--lang javascript --noCache`. Fable emits ESM, so test output receives a
`{"type":"module"}` shim. Webpack consumes those ESM files and preserves the public CommonJS
contract `dist/extension.js`.

Press `F5` to launch an Extension Development Host; `.vscode/tasks.json` runs the Fable and
webpack watch pipeline. Run `npm run modules` once first: the extension analyzes through the
modules in `modules/`, which `npm run compile` does not build.

## Architecture

Code-quality parameters such as function and import counts are enforced by the analyzer, not by hand-written limits here — the analyzer is authoritative on them, so AGENTS.md does not set those numbers. If the analyzer flags a file, fix it (or challenge the analyzer if you believe its verdict is wrong); otherwise treat its output as final. `src/EnergyState.fsproj` has
`EnableDefaultCompileItems=false` behavior, so add every new `.fs` file explicitly in dependency
order.

- **`crates/`**: the analyzer. `esa-grammars` (grammars and parsing), `esa-core` (every rule and
  language adapter, no I/O), `esa-cli` (the `esa` command), `esa-wasm` (the analysis modules the
  extension loads), and `esa-parity` (the golden-file harness). See the sections below.
- **`src/Core/`**: what the extension shares with no analyzer of its own: paths, configuration,
  the finding and report types (`Violation.fs`, `Report.fs`), the directory scan, `.esaignore`,
  and SARIF rendering.
- **`src/Extension/`**: VS Code Fable facade, configuration boundary, analysis-module cache,
  analysis orchestration, editor/Problems presentation, and `Extension.fs` composition root. The
  narrow VS Code bindings (`Host`, `Document`, `Workspace`, `Presentation`, `Diagnostics`,
  `DiagnosticValues`, `Identity`, `Prompt`, `Session`) live in the `src/Extension/Vscode/` subfolder with their
  `Vscode*` prefix dropped from both path and module name. `DecorationModel.fs`,
  `DiagnosticModel.fs`, and `ConfigurationValues.fs` remain pure and have direct Scriptorium
  coverage.
- **`npm/`**: the npm command's launcher and the scripts that build and check the npm packages.
- **`tests/`**: F# Scriptorium suites for the extension and the shared files. `src/test/fixtures/`
  is multi-language analyzer input; it is not product or test implementation source in those
  languages.

### Detector fixtures

Put realistic, multi-function analyzer examples under `src/test/fixtures/<language>/`, with named
positive and negative scenarios for every language a detector supports. State an unsupported
language semantic explicitly as a clean limitation case rather than silently omitting it. Every
fixture is pinned by the golden files (see Output parity), so a new fixture needs
`just parity-bless`. Keep unit tests for thresholds, configuration, and grammar edge cases beside
the detector in `crates/esa-core`.

The extension composition root owns lifecycle state, module caches, decorations, diagnostics,
commands, and editor/document/configuration event subscriptions. Presentation never leaks into
`Core/`.

`EnergyViolation` is the DU/record model in `src/Core/Violation.fs`; it mirrors what the analysis
modules report. A new rule is added in `crates/esa-core`, and needs a `ViolationType` case plus
its presentation mapping in the extension.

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
files are recorded from the native analyzer (`crates/esa-cli`); CI fails when it prints anything
else. The harness is the Rust crate `crates/esa-parity`, and
[`parity/README.md`](parity/README.md) describes the cases and golden layout. A change that alters
findings, messages, scores, or report layout must run `just parity-bless` and commit the updated
golden files; review that diff, because it is the complete list of what the change does to output.
A new fixture needs the same step. Do not edit the golden files by hand.

`parity/command-line/` records the same for command lines the golden cases cannot hold: standard
error, error exits, mixed path arguments, and wildcards. `just command-line-parity` checks it and
`just command-line-parity --bless` rewrites it.

### Grammars

`crates/esa-grammars` holds the tree-sitter grammars as Rust crates and is the only place that
parses. Three rules follow:

- **Grammar and runtime versions are pinned exactly** in `crates/esa-grammars/Cargo.toml`. A
  different release can parse the same text into a different tree. Change a pin on purpose,
  update the grammar's `NOTICE.md` in `grammars/`, then run `just parity-bless` and review what
  moved.
- **A new file suffix goes in both tables:** `suffixToLanguageId` in `src/Core/SupportedFiles.fs`,
  from which the extension's scan chooses files, and `SUFFIXES` in
  `crates/esa-grammars/src/grammar.rs`. A Rust test fails when they differ.
- **Parse through `ParsedSource::parse`**, which hands the text to the parser as UTF-16. With
  UTF-8 input the parser recovers from syntax errors differently, which changes findings. The
  detectors get their tree from `ParsedSource::parse_with_macro_bodies`, which also reads the code
  inside Rust macros (`macro_bodies.rs`); the duplicates comparison reads the plain tree.
- **Ask a node's kind with `NodeKind::kind_name`**, never the runtime's `Node::kind`, which
  measures and validates the name on every call. `clippy.toml` refuses `Node::kind`.

`grammars/` holds each grammar's license and notice; they ship in every package.

### Native analyzer

`crates/esa-core` (analysis, no I/O) and `crates/esa-cli` (the `esa` binary) are the analyzer:
every rule, language, report format, and flag. The extension runs it as WebAssembly modules and
the npm command runs it natively or as WebAssembly.

- **Nothing is skipped silently.** A flag, configuration key, report format, rule, or language
  the analyzer does not have is refused by name (exit code `2`), so a run never reports a file as
  clean without having analyzed it.
- **Paths follow the platform.** A reported path uses the platform's separator; `.esaignore`
  patterns are matched against the slash-separated form. Go through
  `crates/esa-cli/src/paths.rs`, and do not split a path on `/` elsewhere in `esa-cli`.
- **Files are analyzed on several threads.** A scan reads and analyzes its files through
  `crates/esa-cli/src/parallel.rs`, on every processor the run may use; the WASI build, which has
  no threads, takes them one at a time. The report and the failure of a run never depend on the
  number of threads. `esa-core` holds no state shared between files, and must not gain any.
- **One version.** The crates take the workspace version in `Cargo.toml`, which equals the version
  in `package.json`, the default `version` in `action.yml`, and the action tag in the `README.md`
  example; tests in `crates/esa-cli` fail when they differ. Release tooling updates all four
  (`RELEASING.md`).
- **One folder per language.** A language's adapter lives in `crates/esa-core/src/languages/<language>/`,
  with `mod.rs` holding the adapter and its other files named by what they cover (`literals.rs`,
  `structure.rs`), without a language prefix. What several languages share stays directly in `languages/`.
- **Release binaries.** `.github/workflows/native-binaries.yml` builds `esa` with the `dist` profile
  for Linux, macOS, and Windows on x86-64 and ARM64, and `crates/esa-cli/pack-binary.sh` tries and
  packs each. It runs in a release, before the tag is pushed, and on pull requests that change either file. The Linux
  binaries are built in the manylinux_2_28 image and need glibc 2.28.
- **npm packages.** The npm command is `npm/cli.js`: it runs the native analyzer from the
  platform package (`energy-state-analyzer-<os>-<cpu>`) when one is installed, and otherwise the
  same command line built for WASI (`npm/esa.wasm`, built by `npm/build-wasm.sh`, run by
  `npm/wasm.js`). WASI has no working directory and no processes, so the launcher passes the
  directory in `PWD` and runs `git` for the module; `crates/esa-cli/src/host.rs` is the only
  place the command line asks for either. `just wasi-parity` checks that build against the
  golden files and the recorded command lines, and CI installs the package on Alpine (`npm/check-musl.sh`). `npm/build-packages.mjs` builds the platform packages from the release archives,
  `npm/publish-packages.sh` publishes them, and `npm/check-packages.sh` installs and tries them.
  The platform packages are optional dependencies added at release, never committed
  (`RELEASING.md`). Development and the parity harness call `target/release/esa` directly.
- **Language server.** `esa --lsp` (`crates/esa-cli/src/lsp/`) serves an editor the findings of
  its open documents as diagnostics, over standard input and output. It is written on `serde_json`
  alone and runs on one thread. A document gets the findings a scan started in its workspace
  folder reports for it; keep the two in step by going through `project`, `ignore`, and `source`,
  never a second copy of their rules. Nothing but protocol messages may be written to standard
  output while it runs.
- **Zed extension.** `editors/zed/` starts `esa --lsp` in Zed: a command from the user's
  settings or search path, else the native binary of the latest GitHub release. It runs a
  command with `--version` before using it (the one capability `extension.toml` asks for): an
  installed one from before `--lsp` is passed over, and a download is kept only once its binary
  has started. It is a crate
  of its own, outside the workspace, with its own version in `extension.toml`; `just zed-check`
  checks it, and CI does when the folder changes (`.github/workflows/zed.yml`). It depends on the
  archive names of `pack-binary.sh` and the targets of `native-binaries.yml`; a test fails when
  the targets differ.
- A change to analyzer behavior is recorded with `just parity-bless`, and
  `just command-line-parity --bless` where it changes what those runs print. The recorded files
  are never edited by hand.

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
- The `hotspots` feature builds one more module, `esa-hotspots.wasm`, which holds no grammar and
  ranks git history for the Hotspots view.
- The host interface is JSON over exported functions: `esa_alloc`, `esa_free`, `esa_analyze`,
  `esa_duplicates`, and `esa_handles`, and `esa_hotspots` in the hotspots module.
  `crates/esa-wasm/src/request.rs` defines the analysis documents, `duplicates.rs` the documents
  that compare files for the Duplicates view, `hotspots.rs` the history documents, and `abi.rs`
  the memory rules.
- CI builds the modules only when their inputs change (`.github/workflows/wasm.yml`), not for
  every pull request.

## Build and packaging

`npm run fable` writes generated JavaScript and `fable_modules` to ignored `fable-out/`.
`webpack.config.js` consumes only generated `.js`, treats `vscode` as an external, and emits
`dist/extension.js`. The extension bundle holds no parser and no analyzer. Do not add `ts-loader`,
`tsconfig.json`, or TypeScript product tooling back.

The `.vsix` ships the extension bundle and the analysis modules. The npm package ships the
launcher and the WebAssembly command line (`npm/cli.js`, `npm/wasm.js`, `npm/esa.wasm`); the
native binaries are in the platform packages. Neither ships the other's. Keep F# sources, tests,
`fable-out/`, `fable_modules/`, `bin/`, `obj/`, and maps excluded by ignore files.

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

Run `just format`, `just lint`, `just md-lint`, and `just analyze`. After changing Rust, run
`just rust-check`, `just parity`, and `just command-line-parity`. After changing F#, run
`just test`, which needs `npm run modules` once. CI runs the F# suites (`npm run test:extension`,
and `npm run test:modules` where the modules are built) but not the Fantomas check. Triage every
analyzer finding:

- **Real violation**: fix it.
- **Wrong implementation**: add a fixture, then fix the detector and record the change.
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
