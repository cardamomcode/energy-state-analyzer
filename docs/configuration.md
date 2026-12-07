# Configuration

Detector detail is configured at two levels, resolved in this order of increasing precedence:

```text
built-in defaults  <  .esaconfig.json
```

The built-in defaults are the single source of truth for every threshold (see `src/Core/Config.fs`). A project's `.esaconfig.json` layers its values on top for both the editor and CLI/CI. Anything not set in the file falls back to the built-in default. A selected file with malformed JSON or a read error fails configuration instead of silently using defaults; an explicit `--config` path must exist.

## Choosing thresholds

Thresholds are intentional prompts to inspect and improve code, not universal claims about what good code looks like. A finding near a threshold is often the useful moment to simplify a function or clarify a design; passing a threshold does not mean there is nothing left to improve.

Start by fixing a finding when it exposes real design friction. Change a threshold only when the metric or its default is demonstrably a poor fit for the project, and document why the shared configuration differs. For a reviewed, local exception, prefer a specific [`esa-ignore`](detectors/suppression.md) directive to weakening or disabling a detector for the entire project.

## The config file: `.esaconfig.json`

Add a `.esaconfig.json` file to configure thresholds, ratios, and magic-number/string allowlists for a whole project — shared between the editor's live analysis and the CLI/CI scan, so one file drives both. It carries the **detail** values (thresholds, allowlists, ratios). Toggles (`enabled`, `includeTestFiles`, `includeFixtures`) and colors stay in VS Code settings; see [Extension Settings](../README.md#extension-settings) — they are not read from this file. The CLI switches rules per run with [`--only` and `--disable`](cli.md#running-a-subset-of-rules---only-and---disable).

### Discovery

The file is found by walking up parent directories from the start location until `.esaconfig.json` is found or the filesystem root is reached, the same ".gitignore" discovery a linter expects, so one file configures every subtree:

- **Extension:** from the document's folder. A `.esaconfig.json` between the document and its workspace folder makes its folder the document's project root, which also supplies `.esaignore` and the path the analysis sees, so a monorepo package with its own file is analyzed the way a scan run from that package is. Without one, the walk starts at the workspace folder. **Export SARIF Report** resolves each file the same way.
- **CLI:** from the current working directory. A scanned file below a directory with its own `.esaconfig.json` is analyzed with that file, with that directory's `.esaignore`, and under its path from that directory, as a run started there analyzes it. The nearest such directory wins, command-line flags still apply on top, and the report keeps naming the file by its path from the working directory.

When no file is found, the built-in defaults apply. A file that is found must be usable: malformed JSON, an unknown key, or a value of the wrong type is an error, not a fallback to defaults (see [Validation](#validation)).

```bash
npx energy-state-analyzer src --config path/to/.esaconfig.json   # CLI: skip the walk-up, read this exact file
```

`--config <path>` reads that exact path instead of searching upward, and uses it for every file: a nested `.esaconfig.json` is then not looked for. The file must exist and be valid; a missing, unreadable, or invalid file exits `2`.

### Building on another file: `extends`

A nested `.esaconfig.json` replaces the one above it; it does not inherit from it. To inherit, name the file to build on:

```json
{
  "extends": "../../.esaconfig.json",
  "nesting": { "highThreshold": 4 }
}
```

- The path is read from the directory of the file that holds it. The file it names may itself extend another.
- Sections are combined key by key: a value this file sets replaces the one it extends, and everything it leaves out is inherited.
- Allowlists are unioned: an extending file adds entries and cannot remove any, as with the built-in allowlists (see [Allowlists are unioned, not replaced](#allowlists-are-unioned-not-replaced)).
- Every file in the chain is validated like any other. A problem names the file it is in, followed by `(extended by <file>)`. A missing file, or a file that extends itself directly or through others, is an error.

`extends` works the same in the editor and the CLI, and in a file passed with `--config`.

### Schema

Every section is optional; an absent key keeps its default. Numeric keys are camelCase.

```jsonc
{
  "nesting": { "mediumThreshold": 3, "highThreshold": 5 },
  "cyclomaticComplexity": { "mediumThreshold": 10, "highThreshold": 15 },
  "cognitiveComplexity": { "mediumThreshold": 15, "highThreshold": 25 },
  "coherence": {
    "largeFunctionLines": 20,
    "maxLargeFunctions": 5,
    "singleDomainNameShare": 0.7,
    "maxTypeDiversityRatio": 0.4,
    "minTypedCoverage": 0.5,
    "largeFunctionSeverityMultiplier": 1.5,
    "utilsFileFunctionCount": 8,
    "genericFunctionCount": 12,
    "highFunctionCount": 15,
    "importBreadthThreshold": 10,
    "highImportBreadthThreshold": 15,
    "countTypeOnlyImports": true,
    "memberImportFanOutThreshold": 10,
    "siblingOpenThreshold": 7,
    "godClassMethodCountMedium": 15,
    "godClassMethodCountHigh": 25
  },
  "matchOpportunity": { "minBranches": 3 },
  "oversizedBranch": { "lowThreshold": 10, "mediumThreshold": 15, "highThreshold": 25 },
  "errorShadowing": {
    "protectedScope": { "threshold": 0.5, "highThreshold": 0.7, "minItems": 8 },
    "recovery": { "threshold": 0.5, "highThreshold": 0.7, "minItems": 5 },
    "recoveryBlock": { "maxLines": 20 }
  },
  "parameterCount": { "mediumThreshold": 5, "highThreshold": 8 },
  "magicNumber": { "allowlist": [1024, 4096] },
  "magicString": { "minDuplicates": 3, "allowlist": ["pending", "wip"] }
}
```

### Validation

The file is checked against the keys and value types the analyzer reads. Every problem is reported in one message, by dotted path:

```text
energy-state-analyzer: Invalid configuration .esaconfig.json: unknown key "nestng" (expected one of: $schema, nesting, ...); "magicString.minDuplicates" must be an integer
```

- An **unknown key** at any level is an error, so a misspelled section cannot leave a default in force while the project believes its own value applies.
- A **wrongly typed value** is an error: thresholds and counts must be integers, ratios must be numbers, and allowlists must be arrays of numbers or strings.
- A `null` value is treated as "not set", and a top-level `"$schema"` string is accepted and ignored.

The CLI exits `2`. The editor shows the message as a notification and displays no findings until the file is fixed.

### Keys and defaults

| Section | Key | Default | What it controls |
| --- | --- | --- | --- |
| `nesting` | `mediumThreshold` | `3` | Nesting depth above which control-flow blocks are flagged as medium energy. |
| `nesting` | `highThreshold` | `5` | Nesting depth above which blocks are flagged as high energy instead of medium. |
| `cyclomaticComplexity` | `mediumThreshold` | `10` | Cyclomatic complexity above which a function is flagged as medium energy. |
| `cyclomaticComplexity` | `highThreshold` | `15` | Cyclomatic complexity above which a function is flagged as high energy instead of medium. |
| `cognitiveComplexity` | `mediumThreshold` | `15` | Cognitive complexity above which a function is flagged as medium energy. |
| `cognitiveComplexity` | `highThreshold` | `25` | Cognitive complexity above which a function is flagged as high energy instead of medium. |
| `coherence` | `largeFunctionLines` | `20` | Count of code lines (blank, comment, and documentation lines excluded) above which a function counts as "large" for file coherence. |
| `coherence` | `maxLargeFunctions` | `5` | How many large functions (see `largeFunctionLines`) a file may contain before it's flagged for coherence. |
| `coherence` | `singleDomainNameShare` | `0.7` | Share of a file's functions that must share a leading name word, belong to one group of functions that reference one another, or touch one domain type, to treat the file as one coherent domain and skip the function-count sprawl check. |
| `coherence` | `maxTypeDiversityRatio` | `0.4` | Max ratio of distinct parameter/return base types to typed functions (domain types only, for free functions that name enough of them), a stronger cohesion signal when type annotations are trustworthy. |
| `coherence` | `minTypedCoverage` | `0.5` | Minimum share of functions with explicit param/return-type annotations before `maxTypeDiversityRatio` is trusted; below it the detector falls back to `singleDomainNameShare`. |
| `coherence` | `largeFunctionSeverityMultiplier` | `1.5` | A large-function finding is high energy instead of medium when the number of large functions exceeds `maxLargeFunctions` times this value (more than 7 with the defaults). |
| `coherence` | `utilsFileFunctionCount` | `8` | Function count above which a file whose name contains `util`, `helper`, or `common` is flagged for function-count sprawl. |
| `coherence` | `genericFunctionCount` | `12` | Function count above which any other file is flagged for function-count sprawl, unless its names or types show a single domain. |
| `coherence` | `highFunctionCount` | `15` | Function count above which a function-count sprawl finding is high energy instead of medium. |
| `coherence` | `importBreadthThreshold` | `10` | Number of distinct imported modules outside the standard library above which a file is flagged for import sprawl. |
| `coherence` | `highImportBreadthThreshold` | `15` | Number of distinct imported modules outside the standard library above which an import finding is high energy instead of medium. |
| `coherence` | `countTypeOnlyImports` | `true` | TypeScript only: set to `false` to leave `import type` statements out of import breadth and member fan-out. |
| `coherence` | `memberImportFanOutThreshold` | `10` | Number of members imported from one module at which the file is flagged for member fan-out. Kotlin ignores this key and uses a fixed bar of 30. |
| `coherence` | `siblingOpenThreshold` | `7` | F# only: number of opened modules sharing one parent namespace at which the file is flagged for import scope sprawl. |
| `coherence` | `godClassMethodCountMedium` | `15` | Method count a class must exceed before it is measured as a possible [god class](detectors/god-class.md). |
| `coherence` | `godClassMethodCountHigh` | `25` | Method count above which a god-class finding is high energy instead of medium. |
| `matchOpportunity` | `minBranches` | `3` | Branches (if + elif/else-if) keyed on the same variable an chain must have before it's flagged as a match/switch opportunity. |
| `oversizedBranch` | `lowThreshold` | `10` | Steps a match arm, `if`/`else` branch, or anonymous function must exceed before it is flagged as an [oversized branch](detectors/oversized-branch.md), at low energy. |
| `oversizedBranch` | `mediumThreshold` | `15` | Steps above which an oversized branch is medium energy. |
| `oversizedBranch` | `highThreshold` | `25` | Steps above which an oversized branch is high energy. |
| `errorShadowing.protectedScope` | `threshold` | `0.5` | Share of a function's logical items inside one protected try region at which it is flagged as medium energy. |
| `errorShadowing.protectedScope` | `highThreshold` | `0.7` | Share at which protected scope is high energy. |
| `errorShadowing.protectedScope` | `minItems` | `8` | Minimum logical items in a protected try region before it is evaluated. |
| `errorShadowing.recovery` | `threshold` | `0.5` | Share of a function's logical items inside one recovery or cleanup region at which it is flagged as medium energy. |
| `errorShadowing.recovery` | `highThreshold` | `0.7` | Share at which recovery dominance is high energy. |
| `errorShadowing.recovery` | `minItems` | `5` | Minimum logical recovery or cleanup items before it is evaluated. |
| `errorShadowing.recoveryBlock` | `maxLines` | `20` | Maximum nonblank, noncomment lines in each handler or cleanup body. |
| `parameterCount` | `mediumThreshold` | `5` | Parameter count above which a function is flagged for parameter explosion as medium energy. |
| `parameterCount` | `highThreshold` | `8` | Parameter count above which a parameter-explosion violation is flagged as high energy instead of medium. |
| `magicNumber` | `allowlist` | `[0, 1, -1, 2]` | Additional numeric literals to exempt alongside the structural values (see below). The `enabled` toggle stays in VS Code settings. |
| `magicString` | `minDuplicates` | `2` | Times the same string literal must recur at a decision point before it's flagged. |
| `magicString` | `allowlist` | `["", "utf-8", "__main__"]` | String literals never flagged as magic strings, regardless of context. The `enabled` toggle stays in VS Code settings. |

The coherence ratios (`singleDomainNameShare`, `maxTypeDiversityRatio`, `minTypedCoverage`) are floats between `0` and `1`, and `largeFunctionSeverityMultiplier` is a float; every other threshold and count is a plain integer. Most counts are exceeded ("above"); `memberImportFanOutThreshold` and `siblingOpenThreshold` are met ("at"). See [File coherence](detectors/file-coherence.md) for how the signals combine.

### Allowlists are unioned, not replaced

A project's magic-number or magic-string allowlist is **unioned** with the built-in structural/sentinel values rather than replacing them, so the structural literals stay exempt no matter what a project sets:

- Magic numbers always keep `0`, `1`, `-1`, and `2` (plus whatever the file adds).
- Magic strings always keep `""`, `"utf-8"`, and `"__main__"` (plus whatever the file adds).

This matches how the extension already extends its baseline: a project can add domain-specific literals without accidentally un-exempting the ones the detectors rely on.

## Host overrides

### Extension (VS Code settings)

In the editor, `.esaconfig.json` supplies every threshold, ratio, and allowlist. Colors (`energyStateAnalyzer.colors.*`) and detector toggles are only ever read from VS Code, never from the file. Changes to those editor settings take effect immediately on the active editor.

### CLI (command-line flags)

The CLI reads `.esaconfig.json` by default (or `--config <path>`), then applies threshold flags on top of whatever that file set:

```bash
npx energy-state-analyzer src \
  --medium-cyclomatic 8 --high-cyclomatic 12 \
  --medium-cognitive 12 --high-cognitive 20 \
  --medium-nesting 2 --high-nesting 4 \
  --include-test-files
```

Recognized flags: `--medium-nesting`, `--high-nesting`, `--medium-cyclomatic`, `--high-cyclomatic`, `--medium-cognitive`, `--high-cognitive`, `--medium-parameter-count`, `--high-parameter-count`, and `--include-test-files`. Each threshold flag overrides only the value it provides, so a file can set cyclomatic thresholds while a CI run tightens just cognitive. The magic allowlists and `minDuplicates` come from the merged base (file over defaults); `--include-test-files` overrides the test-file exemption, and `--only`/`--disable` switch whole rules off for the run.

`--include-test-files` enables magic-number, magic-string, and opaque-boolean findings in test files;
all three exempt test files by default. A test file is one under a `test` or `tests` directory, or
one whose name starts or ends with the word `test`. The path is read from the working directory
(in the editor, from the project root described in [Discovery](#discovery)), so directories above the project do not count.
For Rust, this includes files under `test/` or `tests/`, plus `test_*.rs`, `*_test.rs`,
`tests.rs`, and `*_tests.rs`. In a production Rust file, inline modules named
`test`/`tests` (including names such as `smoke_tests`) or directly marked
`#[cfg(test)]` receive the same exemption, and so does a function marked `#[test]` or
`#[cfg(test)]` beside production code. Other code in that file stays analyzed.

See [Command-Line Usage](cli.md) for scanning, reports, and diffing against a base branch.
