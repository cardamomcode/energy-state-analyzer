# Energy State Analyzer

Visualizes "energy states" in Python, F#, TypeScript, Kotlin, C++, C#, Erlang, and Rust code as you edit: parts of a file that are complex, deeply nested, or otherwise harder to understand and maintain get highlighted with colored gutter icons, inline decorations, and entries in the Problems panel.

![Energy State Analyzer screenshot](https://raw.githubusercontent.com/cardamomcode/energy-state-analyzer/99f806f/images/energy-state-analyzer.png)

## Features

Real-time analysis of the active Python, F#, TypeScript, Kotlin, C++, C#, Erlang, or Rust file, re-run when typing pauses and on editor focus change, via these detectors (see [docs/detectors](docs/detectors/README.md) for full detail on each):

- [Cyclomatic complexity](docs/detectors/cyclomatic-complexity.md), too many independent execution paths.
- [Cognitive complexity](docs/detectors/cognitive-complexity.md), too hard to read due to nesting.
- [Excessive nesting](docs/detectors/excessive-nesting.md), control-flow blocks nested too deep.
- [File coherence](docs/detectors/file-coherence.md), files that have lost a single responsibility.
- [Magic numbers](docs/detectors/magic-numbers.md), unnamed numeric literals.
- [Magic strings](docs/detectors/magic-strings.md), unnamed string literals at decision points.
- [Parameter explosion](docs/detectors/parameter-explosion.md), functions with too many parameters.
- [Broad Protected Scope](docs/detectors/error-shadowing.md), overly broad protected try bodies.
- [Recovery Dominance](docs/detectors/recovery-dominance.md), recovery policy that dominates a function.
- [Oversized Recovery Block](docs/detectors/oversized-recovery-block.md), individual handlers or cleanup bodies exceeding their line limit.
- [Oversized Branch](docs/detectors/oversized-branch.md), a match arm, `if`/`else` branch, or anonymous function that holds too many steps of its own.
- [Inversion opportunities](docs/detectors/inversion-opportunities.md), nested conditionals that could be guard clauses.
- [Primitive obsession](docs/detectors/primitive-obsession.md), strings/numbers standing in for a real type, and boolean blindness.
- [Match opportunities](docs/detectors/match-opportunities.md), if/elif chains that could be a match/switch.
- [Logical operator as control flow](docs/detectors/logical-operator-control-flow.md), an `if` hidden behind `&&`/`||`.
- [Parse, don't validate](docs/detectors/parse-dont-validate.md), checks whose successful result does not preserve the domain constraint.
- [Opaque boolean literal](docs/detectors/opaque-boolean-literal.md), an unlabeled `true`/`false` at a call site.

Violations are shown three ways:

- A colored background + gutter lightning-bolt icon on the affected lines (orange = high severity, gold = medium, green = low; colors are configurable, see Extension Settings).
- A hover tooltip explaining the specific violation.
- An entry in the Problems panel, sourced as "Energy State Analyzer".

For functions flagged as too complex (cyclomatic or cognitive), a progressive heatmap in the configured high-energy color (orange by default) is also painted across the function body: each contributing line (an `if`, `for`, `and`, etc.) is shaded from light to dark based on how much it drives up that function's complexity relative to its own worst line, so you can see exactly which branches to break apart first, instead of just knowing the function as a whole is complex.

## Energy and Entropy

The energy-state model asks which possibilities a maintainer must distinguish, what knowledge
they need, and how relationships in a design allow a change to have unintended consequences.
The analyzer highlights selected signs of that work: branching, nesting, broad signatures,
implicit meanings, and dependency breadth. These are related signals, not interchangeable
quantities on a common scale, and source code has no thermodynamic unit.

Use findings to remove unnecessary possibilities, preserve domain knowledge, and keep
change local. Severity communicates the seriousness of the detected readability and
maintainability risks under the configured rules. Fix valid findings and document legitimate
exceptions; verify that each change improves the code rather than merely lowering a score. See
[Energy and Entropy](docs/energy-and-entropy.md) for the model, the maintainer's role in
interpreting code, and what the metrics reveal.

The analyzer grew out of the NDC Oslo 2026 talk
[Does This PR Lower the Energy State?](https://www.youtube.com/watch?v=E2w9qOGNJtA) by Dag Brattli,
which introduces the model and the reasoning behind it.

## Command-Line Usage

The same detectors also run headlessly, without VS Code, useful for CI or for an AI coding agent fixing findings in code it just generated and verifying the result:

```bash
npx energy-state-analyzer path/to/file.py   # or .fs / .fsx / .ts / .tsx / .kt / .cpp / .cs / .erl / .rs
```

Coming from 0.x? See [Upgrading to 1.0](docs/upgrading.md). See [docs/cli.md](docs/cli.md) for scanning a whole repo, aggregated markdown/JSON/human reports, and diffing a PR against a base branch. See [docs/agent-integration.md](docs/agent-integration.md) for wiring the CLI into an AI coding agent's edit-and-verify loop.

### Agent skill

Install the companion skill globally for Claude Code, Pi, and Codex directly from this repository:

```bash
npx skills add cardamomcode/energy-state-analyzer \
  --skill energy-state-analyzer --global \
  --agent claude-code --agent pi --agent codex
```

The skill teaches agents how to shape new code for a clean first scan, interpret the JSON report,
fix valid findings without gaming metrics, and verify the result. Omit `--global` to install it only
for the current project, or run the command without agent flags to choose targets interactively.

## Requirements

The extension activates automatically when you open a Python, F#, TypeScript, Kotlin, C++, C#, Erlang, or Rust file; it bundles its own tree-sitter grammars for parsing, so no compiler or external parser is required. F# files only get a `fsharp` language ID (and so trigger analysis) if you have an F# language extension installed (e.g. [Ionide](https://ionide.io/)), VS Code otherwise treats `.fs` files as plain text. Erlang `.erl` and `.hrl` files and Rust `.rs` files are registered by this extension. The CLI recognizes the full VS Code C++ suffix set, including compound template suffixes such as `.hpp.in`; see [Command-Line Usage](docs/cli.md#supported-file-suffixes).

TSX (`.tsx`) uses a dedicated JSX-aware grammar and the same detectors as TypeScript.
The extension analyzes VS Code’s `typescriptreact` documents, including expressions and callbacks
inside JSX. JSX markup itself does not count as control-flow nesting.

## Development

The analyzer is a Rust workspace in `crates/`; the extension's host code and its tests are F#.
Install Rust, the pinned .NET tools (Fable and Fantomas) and npm dependencies, then use the
wrapped commands:

```bash
just setup
just install
just build
just test
```

Fable emits JavaScript with `--lang javascript --noCache` into ignored `fable-out/`; webpack then
creates `dist/extension.js`. `just lint` checks F# formatting, `just format` formats it,
`just rust-check` formats, lints, and tests the Rust workspace, and `just analyze` builds the
analyzer with cargo and runs it against `src/`. Press `F5`
for the Extension Development Host, after `npm run modules` has built the analysis modules once
(this needs Rust with the `wasm32-unknown-unknown` target and clang).

## Extension Settings

Settings split into two concerns: **which detectors run and how they look** live in VS Code (editor-only toggles and colors), while **how strict each detector is** belongs in a project `.esaconfig.json` shared with the CLI/CI.

### Enable/disable detectors and pick colors (VS Code settings)

Every detector has an `enabled` toggle, plus the magic-number/string switches and the color palette. All toggles default to `true`. See each detector's doc (linked under Features above) for what it flags:

- `energyStateAnalyzer.nesting.enabled` (`true`)
- `energyStateAnalyzer.cyclomaticComplexity.enabled` (`true`)
- `energyStateAnalyzer.cognitiveComplexity.enabled` (`true`)
- `energyStateAnalyzer.coherence.enabled` (`true`)
- `energyStateAnalyzer.matchOpportunity.enabled` (`true`)
- `energyStateAnalyzer.parameterCount.enabled` (`true`)
- `energyStateAnalyzer.primitiveObsession.enabled` (`true`)
- `energyStateAnalyzer.parseDontValidate.enabled` (`true`)
- `energyStateAnalyzer.opaqueBoolean.enabled` (`true`)
- `energyStateAnalyzer.logicalControlFlow.enabled` (`true`)
- `energyStateAnalyzer.inversion.enabled` (`true`)
- `energyStateAnalyzer.errorShadowing.enabled` (`true`, family switch)
- `energyStateAnalyzer.recoveryDominance.enabled` (`true`)
- `energyStateAnalyzer.oversizedRecoveryBlock.enabled` (`true`)
- `energyStateAnalyzer.oversizedBranch.enabled` (`true`)
- `energyStateAnalyzer.magicNumber.enabled` (`true`)
- `energyStateAnalyzer.magicString.enabled` (`true`)
- `energyStateAnalyzer.colors.highEnergy` / `.mediumEnergy` / `.lowEnergy` (`#fb8500` / `#ffb703` / `#99dd99`)
- `energyStateAnalyzer.colors.backgroundOpacity` (`0.1`)

### Thresholds and allowlists (`.esaconfig.json`)

Set thresholds, ratios, and magic-number/string allowlists in an `.esaconfig.json` file to share them between the editor and CLI/CI — see [docs/configuration.md](docs/configuration.md) for the schema, per-key defaults, and [guidance on choosing thresholds](docs/configuration.md#choosing-thresholds). A nested file can build on another with [`extends`](docs/configuration.md#building-on-another-file-extends). The keys (all optional; an absent key keeps its default) include:

- `nesting.mediumThreshold` / `highThreshold` (`3` / `5`)
- `cognitiveComplexity.mediumThreshold` / `highThreshold` (`15` / `25`)
- `coherence.largeFunctionLines` (`20`), `maxLargeFunctions` (`5`), `singleDomainNameShare` (`0.7`)
- `matchOpportunity.minBranches` (`3`)
- `parameterCount.mediumThreshold` / `highThreshold` (`5` / `8`)
- `errorShadowing.protectedScope.*` (`threshold` / `highThreshold` / `minItems`: `0.5` / `0.7` / `8`)
- `errorShadowing.recovery.*` (`threshold` / `highThreshold` / `minItems`: `0.5` / `0.7` / `5`)
- `errorShadowing.recoveryBlock.maxLines` (`20`)
- `oversizedBranch.lowThreshold` / `mediumThreshold` / `highThreshold` (`10` / `15` / `25`)
- `magicNumber.allowlist` (`[0, 1, -1, 2]`)
- `magicString.minDuplicates` (`2`), `allowlist` (`["", "utf-8", "__main__"]`)

The magic-number/string `enabled` toggles above remain in VS Code — enabling or disabling a detector is an editor-only convenience, so it stays out of the shared project file.

Changes take effect immediately on the active editor.

To exclude files/folders (e.g. test fixtures, generated code) from both the extension's live analysis and the CLI, add a `.esaignore` file to your workspace root — see [`docs/cli.md`](docs/cli.md#excluding-files-and-folders-esaignore).

## Commands

- **Energy State Analyzer: Analyze Energy State** (`energy-state-analyzer.analyze`), manually re-run analysis on the active editor.
- **Energy State Analyzer: Export SARIF Report** (`energy-state-analyzer.exportSarif`), scan the workspace and write `.energy-state/latest.sarif` for SARIF-compatible tools.

## Known Issues

- Cyclomatic complexity, cognitive complexity, and parameter count analyze anonymous callables in
  all supported languages. File-coherence analysis still counts only named definitions and methods;
  direct anonymous-callable bindings are not yet treated as file or class responsibilities.
- C++ analysis is syntax-only: it does not preprocess macros, resolve includes, instantiate
  templates, or perform type checking. Macro-generated callable syntax is therefore invisible.
- Erlang analysis is syntax-only. Each named function clause is analyzed independently; a
  multi-clause function's complexity and parameter count are reported per clause. Type-based
  parameter checks are not implemented for Erlang. Parse-don't-validate recognizes local
  `case`/`if` validators with an explicit rejecting clause, but not validation spread across
  function clauses. Error-boundary scoring currently skips `try ... of` because its success
  clauses need a separate work count.
- Rust analysis is syntax-only. It recognizes functions, closures, typed parameters, `use`
  imports, and branch expressions, including `match`. Macro-expanded code and type resolution
  are outside the parser. Rust `Result`/`Option` validation and error propagation do not yet
  participate in the parse-don't-validate or error-boundary rules.
- Several detectors have per-language gaps beyond the above, see the "Known limitations" section of the relevant [detector doc](docs/detectors/README.md).
