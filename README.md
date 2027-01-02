# Energy State Analyzer

[![VS Code Marketplace](https://vsmarketplacebadges.dev/version/cardamom-code.energy-state-analyzer.svg)](https://marketplace.visualstudio.com/items?itemName=cardamom-code.energy-state-analyzer)
[![VS Code installs](https://vsmarketplacebadges.dev/installs-short/cardamom-code.energy-state-analyzer.svg)](https://marketplace.visualstudio.com/items?itemName=cardamom-code.energy-state-analyzer)
[![Open VSX](https://img.shields.io/open-vsx/v/cardamom-code/energy-state-analyzer?label=Open%20VSX)](https://open-vsx.org/extension/cardamom-code/energy-state-analyzer)
[![Open VSX downloads](https://img.shields.io/open-vsx/dt/cardamom-code/energy-state-analyzer?label=downloads)](https://open-vsx.org/extension/cardamom-code/energy-state-analyzer)
[![npm](https://img.shields.io/npm/v/energy-state-analyzer?logo=npm)](https://www.npmjs.com/package/energy-state-analyzer)
![Energy state](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/cardamomcode/energy-state-analyzer/badges/energy-state.json)

**Give your AI coding agent a feedback loop for code quality, so it writes code that is easier to understand, change, and test.**

Coding agents produce working code quickly, but often with deep nesting, long functions, sprawling signatures, magic values, and `if` chains that should be a `match`. Energy State Analyzer turns those patterns into concrete, line-numbered findings with remediation guidance. An agent can read them as JSON, fix the valid ones, and verify the result. It does this inside its own edit-and-verify loop, before a human sees the code.

The fixes the analyzer asks for tend to make code easier to test. Splitting a many-path function into named steps, narrowing a long parameter list, replacing a flag with a distinct type, and flattening nested conditionals each leave smaller units with explicit inputs and fewer paths to cover. Easier testing is the mechanism behind the robustness: an agent that writes testable code is more likely to cover it, and so to catch its own mistakes.

The same detectors also run in your editor and in CI, with the same configuration, so humans and agents work to one standard.

Supports **Python, F#, TypeScript (including TSX), Kotlin, C++, C#, Erlang, and Rust**. It bundles its own parsers, so no compiler or external tooling is needed, and analysis runs locally. Your source code is not uploaded anywhere.

![Energy State Analyzer screenshot](https://raw.githubusercontent.com/cardamomcode/energy-state-analyzer/99f806f/images/energy-state-analyzer.png)

## How an agent uses it

```text
write or edit code  →  analyze  →  triage findings  →  fix valid findings  →  verify and re-analyze
```

1. The agent writes code, then runs the CLI on the files it touched.
2. The CLI returns findings as JSON: location, rule, severity, and a concrete suggested fix.
3. The agent fixes the valid findings, checks that behavior is unchanged, and scans again.
4. The exit code gates the loop. A scan exits `1` when it finds a medium- or high-severity finding, and `--fail-on` moves that line.

```bash
npx energy-state-analyzer path/to/file.py --report json   # or .fs / .fsx / .ts / .tsx / .kt / .cpp / .cs / .erl / .rs
```

Findings are advice to review, not a score to game. A finding can be a false positive, and a lower number can still hide a worse design. The agent skill below teaches this distinction explicitly. See [docs/agent-integration.md](docs/agent-integration.md) for output formats, exit codes, and example workflows.

### Install the agent skill

A companion skill teaches Claude Code, Pi, and Codex how to shape new code for a clean first scan, interpret the JSON report, fix findings without gaming metrics, and verify the outcome:

```bash
npx skills add cardamomcode/energy-state-analyzer \
  --skill energy-state-analyzer --global \
  --agent claude-code --agent pi --agent codex
```

Omit `--global` to install it for the current project only, or omit the agent flags to choose targets interactively.

## Command line and CI

The CLI scans a single file, a directory, or a whole repository. It produces JSON, Markdown, SARIF, or human-readable reports, and can compare a pull request against its base branch. The analyzer is a native binary, so checking a single file takes about 12 ms, fast enough to run after every edit.

```bash
npx energy-state-analyzer src                      # scan a directory
npx energy-state-analyzer --base-ref origin/main   # compare against a base branch
```

The repository also ships a GitHub Action that posts a sticky pull request comment, either as a full scan or as a diff against the base branch. The diff comment is headed **Does this PR Lower the Energy State? Diff vs `origin/main`**, the question from the [talk](https://www.youtube.com/watch?v=E2w9qOGNJtA) behind the analyzer, and answers it in one line, then per file: base score, head score, and whether the file improved, worsened, or is new. Rises and falls are never added together: ten points gained in one file are not cancelled by ten lost in another, so a mix reads "Mixed" with both totals. Below the table, the comment also gives the **total score** of every analyzed file and what the PR did to it. It is not part of the verdict: it keeps a high total visible when every pull request on its own reads zero. A team can review whether a change raised or lowered the complexity of the code it touches, and the action can fail the check when a file gets worse. See [docs/cli.md](docs/cli.md).

To add it to a repository, put this in `.github/workflows/energy-state.yml`:

```yaml
name: Energy state
on:
  pull_request:

permissions:
  contents: read
  pull-requests: write

jobs:
  diff:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v6
        with:
          fetch-depth: 0 # the diff reads the base revision of each changed file
      - uses: cardamomcode/energy-state-analyzer@v2.8.0
        with:
          base-ref: origin/${{ github.base_ref }}
```

The step fails when a changed file scores worse than on its base; set `fail-on-regression: "false"` to only report. Pull requests from forks get no write token, so there set `post-comment: "false"` and post the uploaded report from a second workflow. The comment renders like this:

> **Does this PR Lower the Energy State? Diff vs `origin/main`**
>
> **Mixed:** +9 in 1 file, -9 in 1 file. The largest rise is `src/foo.py` (+9).
>
> | File | Base | Head | Δ | Status |
> | --- | --- | --- | --- | --- |
> | src/foo.py | 4 | 13 | +9 | 🔴 worsened |
> | src/bar.ts | 9 | 0 | -9 | 🟢 improved |
> | src/new.py | — | 5 | — | 🆕 new |
>
> _3 files changed, 1 worsened, 1 improved, 1 new._
>
> **Total score: 1247** across 312 files, +5 with this PR.

A repository can also show a status badge in its README, with the share of files that have no medium or high findings. See [docs/badge.md](docs/badge.md).

## In the editor

The extension shows the same findings as you type, so you can see where code is hard to understand. It re-runs when typing pauses and when you switch editors. It activates when you open a supported file.

Install **Energy State Analyzer** (publisher `cardamom-code`) from the editor's extension view:

- **VS Code:** the Visual Studio Code Marketplace.
- **Editors that use Open VSX:** [Open VSX](https://open-vsx.org/extension/cardamom-code/energy-state-analyzer) is the extension registry of Grok Build (formerly Cursor), VSCodium, Eclipse Theia, and Ona (formerly Gitpod), among others.

- A colored background and a gutter icon on the affected lines: orange for high severity, gold for medium, green for low. The colors are configurable.
- A hover tooltip that explains the specific finding.
- An entry in the Problems panel, sourced as "Energy State Analyzer".
- For functions flagged as too complex, a heatmap across the body. Each contributing line is shaded by how much it adds to that function's complexity, relative to its worst line.

### Hotspots

A file that scores badly matters most when it also changes often. The **Energy State** side bar has a **Hotspots** view that ranks the files of each workspace folder by **commits × score** over the last six months of git history, the same ranking as the CLI's [`--hotspots`](docs/cli.md#where-the-cost-is---hotspots). Each row shows the file, its directory, and the numbers it is ranked by; click one to open it. The same files are marked in the Explorer with a badge, in a warmer color the closer they are to the heaviest, and the folders above them take the color.

The view reads the history when you first open it, when you press its refresh button, when its settings change, when the repository moves to another commit (a commit, a checkout, a pull), and a few seconds after a supported file, `.esaconfig.json`, or `.esaignore` is saved, deleted, renamed, or changed on disk. It does not follow unsaved edits: it ranks the files as they are on disk. Only files with at least `minCommits` commits in the window are analyzed, and of those only the ones that changed since the last reading are analyzed again. A shallow clone has no history to read, and the view says so. A file that cannot be analyzed is left out of the ranking and named in a row of the view. With several workspace folders, each gets a row that holds its own hotspots.

### High energy files

Below Hotspots, the side bar has a **High Energy Files** view, collapsed until you open it. It lists files with findings, highest score first, whether or not anyone has changed them lately, and needs no git repository. The score is the additive one of the reports: 1 for each low, 4 for each medium, and 9 for each high finding. The 50 highest-scoring files are listed, and a row says how many more have findings. The CLI's human report ranks its files by a different score, from 0 to 10, so the two orders can differ.

Scanning takes time, so it scans only while it is open: when you first open it, when you press its refresh button, and after files change on disk, a commit or checkout, or a change of settings. What changes while it is closed is scanned when you open it again. It shares its analyses with Hotspots, so a file is analyzed once for both.

F# files only receive a language ID if an F# extension such as [Ionide](https://ionide.io/) is installed. Otherwise VS Code treats `.fs` files as plain text. Erlang (`.erl`, `.hrl`) and Rust (`.rs`) files are registered by this extension.

In a large workspace folder it ranks only where you are working; see [Large workspaces](#large-workspaces).

### Duplicates

Below High Energy Files, the side bar has a **Duplicates** view, collapsed until you open it. It lists code that is written in several places, the group that repeats the most first, as [`esa --duplicates`](docs/cli.md#code-written-more-than-once---duplicates) does on the command line. A group is a function, a block, or a run of statements that occurs at least three times with at least 30 tokens; copies may differ in their names and literals, not in their structure. Its row names the files of its copies and says how many copies there are and how large each is, and its tooltip says what the copies call the names they disagree on. Open a group to see its copies, and choose a copy to see its lines. The 20 groups that repeat the most are listed, and a row says how many more there are.

A list of duplicates is evidence, not a finding: it adds nothing to a file's score, and three copies that change for different reasons are better left apart. Signatures, and what a trait or interface dictates in Rust, are not counted as copies and add nothing to the size of one, so a function is as large as its body. Test files are compared only with `energyStateAnalyzer.includeTestFiles`.

It compares the files only while it is open: when you first open it, when you press its refresh button, and after files change on disk, a commit or checkout, or a change of settings. Whether a piece of code is a copy depends on every other file, so each time it reads and compares all of them. That takes well under a second for most folders; where it takes longer than a second, the view no longer compares by itself after a change, its header says that the list is out of date, and the refresh button compares again.

In a large workspace folder it compares only the files where you are working, so a copy in another package is not found; see [Large workspaces](#large-workspaces). The command line compares whatever paths you give it.

### Large workspaces

In a workspace folder with more than 1,000 supported files, Hotspots, High Energy Files and Duplicates cover only where you are working, as your open tabs say:

- The package of each open file, meaning the nearest folder above it with a `package.json`, `Cargo.toml`, `pyproject.toml`, `.esaconfig.json`, or `*.fsproj`. A package inside it is left out until you open a file there.
- For a file in no package, or in one only at the top of the workspace folder, its own folder and one level below.
- At most 500 files of each, set by `energyStateAnalyzer.scope.maxFilesPerPackage`.

The header of each view names what is ranked, and rows say what was not scanned. The views follow your tabs as you open and close them.

In Hotspots the limit counts only files that changed often enough to be hotspots, and the git history is still read for the whole repository. The Explorer badges cover the same scope.

### Files left out of the views

In a workspace of any size, Hotspots, High Energy Files and Duplicates leave out generated files: those marked `linguist-generated` in `.gitattributes`, and those with `@generated`, `DO NOT EDIT`, or `<auto-generated` in their first lines. They also leave out files over 500 kB. A row says how many were left out.

### Focusing on some rules

To look at one kind of finding at a time, run **Energy State Analyzer: Focus on Rules…** from the Command Palette or the filter button of the High Energy Files view, and choose one or more rules by name or rule ID, such as `magic` or `ESA002`. Until you clear the focus:

- The editor's highlights and the Problems panel show only the findings of those rules. Findings of other open files leave the Problems panel when the focus changes and come back, under the new focus, when you return to the file.
- High Energy Files ranks the files by those rules alone and leaves out files they do not flag. Nothing is scanned again.
- A syntax error is always shown, since it means the file could not be read in full and the rules in focus may have missed findings.

A narrowed focus is named in the status bar and in the header of High Energy Files, so that fewer findings are not mistaken for cleaner code. Choose no rule, or run **Energy State Analyzer: Clear Rule Focus**, to show every rule again. The focus is kept for the workspace between sessions and is not a setting: it changes nothing for the CLI, the SARIF export, Hotspots, or Duplicates. To stop a rule from running at all, use its `enabled` setting instead.

## What it detects

Each detector has its own page with examples, rationale, and known limitations. Every finding includes remediation guidance, and SARIF output adds stable `ESA###` rule IDs. See [docs/detectors](docs/detectors/README.md).

| Detector | Flags |
| --- | --- |
| [Cyclomatic complexity](docs/detectors/cyclomatic-complexity.md) | Too many independent execution paths |
| [Cognitive complexity](docs/detectors/cognitive-complexity.md) | Code that is hard to read because of nesting |
| [Excessive nesting](docs/detectors/excessive-nesting.md) | Control-flow blocks nested too deep |
| [Oversized block](docs/detectors/oversized-block.md) | A match arm, branch, loop body, `try` body, handler, or anonymous function holding too many steps |
| [Parameter explosion](docs/detectors/parameter-explosion.md) | Functions with too many parameters |
| [File coherence](docs/detectors/file-coherence.md) | Files that have lost a single responsibility |
| [Inversion opportunities](docs/detectors/inversion-opportunities.md) | Nested conditionals that could be guard clauses |
| [Match opportunities](docs/detectors/match-opportunities.md) | `if`/`elif` chains that could be a `match` or `switch` |
| [Logical operator as control flow](docs/detectors/logical-operator-control-flow.md) | An `if` hidden behind `&&` or `\|\|` |
| [Magic numbers](docs/detectors/magic-numbers.md) | Unnamed numeric literals |
| [Magic strings](docs/detectors/magic-strings.md) | Unnamed string literals at decision points |
| [Primitive obsession](docs/detectors/primitive-obsession.md) | Strings or numbers standing in for a real type, and boolean blindness |
| [Parse, don't validate](docs/detectors/parse-dont-validate.md) | Checks whose successful result does not preserve the domain constraint |
| [Opaque boolean literal](docs/detectors/opaque-boolean-literal.md) | An unlabeled `true` or `false` at a call site |
| [Impedance mismatch](docs/detectors/impedance-mismatch.md) | A function that a file defines and whose callers in that file adapt to it in the same way, before the call or after it. Opt-in: `--enable impedance-mismatch` |

## The idea behind it

The energy-state model asks which possibilities a maintainer must distinguish, what knowledge they need, and how the relationships in a design allow a change to have unintended consequences. The analyzer highlights selected signs of that work: branching, nesting, broad signatures, implicit meanings, and dependency breadth.

These are related signals, not interchangeable quantities on a common scale, and source code has no thermodynamic unit. Use findings to remove unnecessary possibilities, preserve domain knowledge, and keep change local. Fix valid findings and document legitimate exceptions. Check that each change improves the code and does not merely lower a score.

See [Energy and Entropy](docs/energy-and-entropy.md) for the full model. It grew out of the NDC Oslo 2026 talk [Does This PR Lower the Energy State?](https://www.youtube.com/watch?v=E2w9qOGNJtA) by Dag Brattli.

## Configuration

Settings are split by purpose. Editor behavior lives in VS Code. Strictness lives in a project file that the editor and the CLI share.

### Project rules: `.esaconfig.json`

Thresholds, ratios, and allowlists go in `.esaconfig.json`, so local analysis and CI always agree. Every key is optional, and an absent key keeps its default. A nested file can build on another with [`extends`](docs/configuration.md#building-on-another-file-extends). See [docs/configuration.md](docs/configuration.md) for the schema and [guidance on choosing thresholds](docs/configuration.md#choosing-thresholds).

| Key | Default |
| --- | --- |
| `nesting.mediumThreshold` / `highThreshold` | `3` / `5` |
| `cognitiveComplexity.mediumThreshold` / `highThreshold` | `15` / `25` |
| `coherence.largeFunctionLines` / `maxLargeFunctions` / `singleDomainNameShare` | `20` / `5` / `0.7` |
| `matchOpportunity.minBranches` | `3` |
| `parameterCount.mediumThreshold` / `highThreshold` | `5` / `8` |
| `oversizedBlock.lowThreshold` / `mediumThreshold` / `highThreshold` | `10` / `15` / `25` |
| `impedanceMismatch.minCalls` / `minShare` | `3` / `0.75` |
| `magicNumber.allowlist` | `[0, 1, -1, 2]` |
| `magicString.minDuplicates` / `allowlist` | `2` / `["", "utf-8", "__main__"]` |

Changes take effect immediately in the active editor.

### Editor settings (VS Code)

Every detector has an `enabled` toggle that defaults to `true`, except `impedanceMismatch`, which is opt-in while the rule is new and defaults to `false`. Enabling or disabling a detector is an editor-only convenience, so it stays out of the shared project file.

| Setting | Default |
| --- | --- |
| `energyStateAnalyzer.<detector>.enabled` | `true` (`false` for `impedanceMismatch`) |
| `energyStateAnalyzer.colors.highEnergy` / `mediumEnergy` / `lowEnergy` | `#fb8500` / `#ffb703` / `#99dd99` |
| `energyStateAnalyzer.colors.backgroundOpacity` | `0.1` |
| `energyStateAnalyzer.hotspots.since` | `6.months` (anything `git log --since` reads) |
| `energyStateAnalyzer.hotspots.minCommits` | `2` |
| `energyStateAnalyzer.hotspots.maxFilesPerCommit` | `50` (a bigger commit is a bulk change and is not counted) |
| `energyStateAnalyzer.hotspots.explorerBadges` | `true` |
| `energyStateAnalyzer.duplicates.minTokens` | `30` (the fewest tokens a piece of code needs to be compared) |
| `energyStateAnalyzer.duplicates.minCopies` | `3` (the fewest places a piece must be written in to be listed) |
| `energyStateAnalyzer.scope.maxFilesPerPackage` | `500` |
| `energyStateAnalyzer.hotspots.refreshOnSave` | `true` (update Hotspots, High Energy Files and Duplicates a few seconds after files change) |

The `<detector>` segment is one of: `nesting`, `cyclomaticComplexity`, `cognitiveComplexity`, `coherence`, `matchOpportunity`, `parameterCount`, `primitiveObsession`, `parseDontValidate`, `opaqueBoolean`, `logicalControlFlow`, `inversion`, `oversizedBlock`, `impedanceMismatch`, `magicNumber`, `magicString`.

### Excluding files

To exclude test fixtures, generated code, or other paths from both the editor and the CLI, add an `.esaignore` file at the workspace root. See [docs/cli.md](docs/cli.md#excluding-files-and-folders-esaignore).

## Commands

- **Energy State Analyzer: Analyze Energy State** (`energy-state-analyzer.analyze`) re-runs analysis on the active editor.
- **Energy State Analyzer: Export SARIF Report** (`energy-state-analyzer.exportSarif`) scans the workspace and writes `.energy-state/latest.sarif` for SARIF-compatible tools.
- **Energy State Analyzer: Show Hotspots** (`energy-state-analyzer.showHotspots`) opens the Hotspots view.
- **Energy State Analyzer: Refresh Hotspots** (`energy-state-analyzer.refreshHotspots`) reads the history again.
- **Energy State Analyzer: Refresh High Energy Files** (`energy-state-analyzer.refreshHighEnergyFiles`) scans the files again.
- **Energy State Analyzer: Refresh Duplicates** (`energy-state-analyzer.refreshDuplicates`) compares the files again.
- **Energy State Analyzer: Focus on Rules…** (`energy-state-analyzer.focusRules`) asks which rules to show findings of; see [Focusing on some rules](#focusing-on-some-rules).
- **Energy State Analyzer: Clear Rule Focus** (`energy-state-analyzer.clearRuleFocus`) shows the findings of every rule again.

## Language notes and known limitations

Analysis is syntax-based. It does not compile, resolve imports, or perform type checking.

- **All languages.** Cyclomatic complexity, cognitive complexity, and parameter count cover anonymous callables. File-coherence analysis still counts only named definitions and methods.
- **TypeScript.** TSX uses a dedicated JSX-aware grammar and the same detectors as TypeScript. JSX markup itself does not count as control-flow nesting.
- **C++.** The analyzer does not preprocess macros, resolve includes, or instantiate templates, so macro-generated callable syntax is invisible. The CLI recognizes the full VS Code C++ suffix set, including compound suffixes such as `.hpp.in`; see [supported file suffixes](docs/cli.md#supported-file-suffixes).
- **Erlang.** Each named function clause is analyzed independently, so complexity and parameter count are reported per clause. Type-based parameter checks are not implemented. Parse-don't-validate recognizes local `case`/`if` validators with an explicit rejecting clause, but not validation spread across function clauses. The oversized-block rule skips `try ... of` because its success clauses continue the protected work.
- **Rust.** The analyzer recognizes functions, closures, typed parameters, `use` imports, and branch expressions including `match`. Macros are not expanded, but the code written inside one is analyzed when it is Rust: the block of `result! { … }`, the arguments of `assert!(…)`, the items of `cfg_unix! { … }`. `let!`, `and!`, and the other keywords of the [letbang](https://github.com/dbrattli/letbang) crate are read as the plain keywords they stand for. Arguments in another syntax, such as `json!({"key": 1})`, and code that is only generated or spelled out, in `quote!` and `stringify!`, are not analyzed, and neither is a macro under `#[cfg(test)]`. Type resolution is outside the parser. `Result` and `Option` validation and error propagation do not yet participate in the parse-don't-validate rule.

Several detectors have further per-language gaps. See the "Known limitations" section of each [detector page](docs/detectors/README.md).

## Documentation

- [Detector reference](docs/detectors/README.md)
- [Configuration](docs/configuration.md)
- [Command-line usage](docs/cli.md)
- [Status badge](docs/badge.md)
- [Agent integration](docs/agent-integration.md)
- [Energy and Entropy](docs/energy-and-entropy.md)
- [Upgrading from an earlier version](docs/upgrading.md)
- [Changelog](CHANGELOG.md)

## Contributing and development

The analyzer is a Rust workspace in `crates/`. The extension's host code and its tests are F#. Install Rust, the pinned .NET tools (Fable and Fantomas), and the npm dependencies, then use the wrapped commands:

```bash
just setup
just install
just build
just test
```

Fable emits JavaScript with `--lang javascript --noCache` into the ignored `fable-out/` directory, and webpack then creates `dist/extension.js`.

| Command | Purpose |
| --- | --- |
| `just lint` | Check F# formatting |
| `just format` | Format F# code |
| `just rust-check` | Format, lint, and test the Rust workspace |
| `just analyze` | Build the analyzer with cargo and run it against `src/` |

To debug the extension, press `F5` for the Extension Development Host after running `npm run modules` once. This builds the analysis modules and needs Rust with the `wasm32-unknown-unknown` target and clang. Architecture notes are in [docs/architecture.md](docs/architecture.md) and [docs/source-guide.md](docs/source-guide.md).

## License

Released under the [MIT License](LICENSE).
