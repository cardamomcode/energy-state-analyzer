# Command-Line Usage

The same detectors also run headlessly, without VS Code, useful for CI or for an AI coding agent that wants to fix findings in code it just generated and verify the result. Published to npm, so no clone or install step is required:

```bash
npx energy-state-analyzer path/to/file.py   # or .fs / .fsx / .ts / .tsx / .kt / .cpp / .cs / .erl / .rs
```

Or install it as a project/global dependency and call it directly:

```bash
npm install --save-dev energy-state-analyzer
npx energy-state-analyzer path/to/file.py
```

On Linux (glibc), macOS, and Windows, on x86-64 and ARM64, npm also installs a package with a
native build of the analyzer, and the command runs that. Elsewhere (Alpine Linux, for one), or
when that package could not be installed, the command runs the same analyzer built as WebAssembly,
which needs Node 20 or later and does not run on Windows. Both give the same output; the
WebAssembly build is about half as fast. Set `ENERGY_STATE_ANALYZER_ENGINE` to `native` or `wasm`
to choose one; `native` fails when the native build is absent.

It prints violations as JSON to stdout and exits `1` if any medium/high-severity violation was found (`0` otherwise), so it can gate a loop:

```bash
npx energy-state-analyzer path/to/file.py \
  --medium-cyclomatic 8 --high-cyclomatic 12 \
  --medium-cognitive 12 --high-cognitive 20
```

All threshold flags are optional: `--medium-nesting`, `--high-nesting`, `--medium-cyclomatic`, `--high-cyclomatic`, `--medium-cognitive`, `--high-cognitive`, `--medium-parameter-count`, and `--high-parameter-count`.
Unknown flags, invalid flag values, missing explicit paths, and unsupported explicit files exit `2`. Standard error names every problem with the flags, a line for each: first the flags that are unknown or lack a value, and once those are right, every invalid value, and then every flag that does not go with the others. An existing directory or supported glob that matches no files still produces a zero-file report. A malformed `.esaconfig.json`, one with unknown keys or wrongly typed values, or a missing explicit `--config` file also exits `2`.

## Choosing what fails the run: `--fail-on`

By default a scan exits `1` when it finds any medium- or high-severity violation. `--fail-on` sets the lowest severity that does:

```bash
npx energy-state-analyzer src --fail-on high   # only high findings fail the run
npx energy-state-analyzer src --fail-on low    # any finding fails the run
```

| Level | Exits `1` when the scan finds |
| --- | --- |
| `low` | any finding |
| `medium` (default) | a medium or high finding |
| `high` | a high finding |

The report is unchanged: every finding is still printed whatever the level. `--fail-on high` suits adopting the analyzer on an existing codebase, and `--fail-on low` suits a loop that should not stop while anything is reported, including an unused `esa-ignore` or a [`syntax-error`](detectors/syntax-errors.md).

The flag applies to scan mode. Diff mode (`--base-ref`) fails on a worsened file, not on a severity, so combining the two is a usage error (exit `2`).

A failure to analyze, such as an unreadable file, a failed `git` command, or an unknown `--base-ref`, exits `3`, so a script can tell it from a finding (`1`).

`--help` (or `-h`) prints usage and `--version` prints the installed version; both exit `0`.

A file the parser cannot read completely is not reported as clean: it carries a low-severity [`syntax-error`](detectors/syntax-errors.md) finding, because the other rules only saw part of it.

## Running a subset of rules: `--only`, `--disable`, and `--enable`

Every rule runs by default, except the rules that are opt-in. `--disable` switches rules off for one run, `--only` runs just the rules it names, and `--enable` switches opt-in rules on:

```bash
npx energy-state-analyzer src --disable magic,coherence
npx energy-state-analyzer src --only complexity,cognitive
npx energy-state-analyzer src --enable impedance-mismatch
```

Rules are named by the `type` string of the JSON report, the same word used after `esa-ignore:`:

`nesting`, `complexity`, `cognitive`, `coherence`, `magic`, `parameters`, `inversion`, `primitive-obsession`, `match-opportunity`, `logical-control-flow`, `opaque-boolean`, `parse-dont-validate`, `oversized-block`, `impedance-mismatch`.

- `magic` covers both magic numbers and magic strings, which share one report type.
- `suppression` and [`syntax-error`](detectors/syntax-errors.md) cannot be switched off: they report on the trustworthiness of the run itself.
- [`impedance-mismatch`](detectors/impedance-mismatch.md) is opt-in while the rule is new: it runs when `--enable` or `--only` names it.
- `--only` cannot be combined with `--disable` or `--enable`, and an unknown or empty rule list exits `2`. `--enable` and `--disable` can be given together, and a rule named by both is off.
- A flag given more than once adds its lists together: `--disable magic --disable coherence` is `--disable magic,coherence`.
- Thresholds are unaffected, and the flags work in both scan and diff mode.

In a partial run, an `esa-ignore` directive that names a switched-off rule is not reported as unused, because the finding it suppresses was never produced. A bare `esa-ignore` is likewise not reported while any rule is switched off. An opt-in rule that nobody switched on does not count as switched off, so an unused bare `esa-ignore` is still reported in an ordinary run.

These flags are the CLI's counterpart to the editor's per-detector `enabled` settings. Neither is read from `.esaconfig.json`, so a repository's shared configuration cannot switch a rule off or on for everyone; a CI job that wants a narrower run, or an opt-in rule, says so on its own command line. The language server (`--lsp`) takes no flags, so it does not run an opt-in rule.

## Supported file suffixes

| Language | CLI suffixes |
| --- | --- |
| Python | `.py` |
| F# | `.fs`, `.fsx`, `.fsi` |
| TypeScript / TSX | `.ts`, `.tsx` |
| C# | `.cs`, `.csx` |
| Erlang | `.erl`, `.hrl` |
| Rust | `.rs` |
| Kotlin | `.kt`, `.kts` |
| C++ | `.cpp`, `.cppm`, `.cc`, `.ccm`, `.cxx`, `.cxxm`, `.c++`, `.c++m`, `.hpp`, `.hh`, `.hxx`, `.h++`, `.h`, `.ii`, `.ino`, `.inl`, `.ipp`, `.ixx`, `.mpp`, `.mxx`, `.tpp`, `.txx`, `.hpp.in`, `.h.in` |

Suffix matching is case-insensitive and longest-first, so generated header templates such as
`config.hpp.in` resolve as C++. The C (`.c`, `.i`), CUDA (`.cu`, `.cuh`), and Objective-C++ (`.mm`)
suffixes are deliberately not routed to the C++ adapter.

## Scanning a repo or subtree

Pass a file, more than one path, a directory, or a pattern such as `dir/**/*.ext` to scan every supported file underneath it (skipping dependency, generated, and test-output directories such as `node_modules`, `.git`, `bin`, `obj`, `dist`, `out`, `build`, Fable outputs, Python environments and caches, Gradle caches, and Rust/Maven `target`) and get an aggregated report:

```bash
npx energy-state-analyzer src --report md
```

```text
# Energy State Report

**3 files scanned** — 2 with no findings, 1 with findings

| File | Score | High | Medium | Low |
| --- | --- | --- | --- | --- |
| src/foo.py | 13 | 1 | 1 | 0 |
| src/bar.ts | 0  | 0 | 0 | 0 |
| src/baz.fs | 0  | 0 | 0 | 0 |

**Total score: 13** (1 high, 1 medium, 0 low)
```

`--report json` prints the same data as a structured `{ files, filesScanned, totalScore, totalCounts }` object instead. `files` lists only files with at least one finding, and `filesScanned` records how many files were scanned, so a fully clean scan is distinguishable from one that matched nothing. Every listed file has a `violations` array: each finding includes its zero-based `line` and `column`, `type`, `severity`, detector `message` (including its suggested fix), and any `hotspots`. This makes the JSON report the preferred format for coding agents (Claude, Codex, and similar) as well as scripts — and it is the default scan output. The per-file **score** is a simple heuristic, `1×low + 4×medium + 9×high` violation counts, meant for spotting hotspots and tracking direction over time, not a measure of overall code quality. Severity communicates the seriousness of detected readability and maintainability risks under the configured rules; use each finding's location and suggested fix to resolve it. No findings means no enabled rule reported a pattern within its coverage; it does not establish that the code is easy to understand or safe to change. See [Energy and Entropy](energy-and-entropy.md) for how to interpret these signals.

Every report names a file by its path from the working directory, written with `/` on every platform, so a report is the same on Windows as elsewhere.

### SARIF for code-scanning tooling: `--report sarif`

SARIF 2.1.0 is the format to pick when the consumer is an editor or a code-scanning service:

```bash
npx energy-state-analyzer src --report sarif
```

Each SARIF result has a stable `ESA###` rule ID (for example, `ESA006` for magic literals), a one-based source location, a severity mapped to SARIF `error`/`warning`/`note`, and the detector message with its concrete remediation guidance. The default JSON report carries the same findings in a flat `files[].violations[]` shape at roughly half SARIF's size, so there is nothing to walk; use `md` or `human` for human-readable output.  SARIF is available for scan mode only: with `--base-ref`, `--report sarif` is a usage error (exit `2`), because SARIF has no form for a comparison. A comparison prints its score-delta Markdown table, or JSON with `--report json`; `--report human` gives the table.

In VS Code, run **Energy State Analyzer: Export SARIF Report** to scan the open workspace and write `.energy-state/latest.sarif`. Optionally install the [SARIF Viewer](https://marketplace.visualstudio.com/items?itemName=MS-SarifVSCode.sarif-viewer) and open that file for its report panel, grouping, and filtering.

A pattern has two wildcards: `*` stands for any run of characters inside one file or directory name, and `**` as a whole path component stands for any number of directories, including none. So `src/**/*.py` names every Python file beneath `src`, `src/*.py` only those directly in it, and `packages/*/src/**/*.ts` the TypeScript sources of every package. Letter case is ignored. There is no `?`, character class, brace expansion, or negation; pass explicit directories or files for anything more complex. A pattern never reaches into a directory the scan skips or `.esaignore` excludes. Quote a pattern so the shell does not expand it first.

### Excluding files and folders: `.esaignore`

Add a `.esaignore` file next to where you run the CLI (or, for the extension, next to the document's `.esaconfig.json` or in its workspace folder) to exclude paths from both `--report`/scan mode and `--base-ref` diff mode. One pattern per line:

```text
# A comment has a line of its own.
# A literal path matches it and everything under it:
src/test/fixtures
# A bare name with no '/' matches at any depth:
generated
# A basename glob: '*' stands for any run of characters in the file name:
*.generated.ts
```

The CLI always honors the `.esaignore` in the working directory. For a file below a nested `.esaconfig.json` (see [Discovery](configuration.md#discovery)) it also honors the `.esaignore` beside that file, with patterns relative to it.

In the editor, a document under a nested `.esaconfig.json` reads only the `.esaignore` beside that file, with patterns relative to it; the one in the workspace folder no longer applies to that document. **Export SARIF Report** scans from the workspace folder, so it honors the workspace folder's `.esaignore` everywhere and a nested project's `.esaignore` for that project's files.

This isn't a full `.gitignore` engine: no negation, no `**`, no brace expansion — just literal path/prefix matches and single-segment basename globs. A line this matcher cannot read is an error that names the file and the line, and the run exits `2`: a negation (`!keep.py`), a leading `/` or `./`, a `*` together with a `/` (`src/*.gen.py`, `**/locked`), a backslash, or a comment after a pattern on the same line.

A file or directory that you name on the command line and that `.esaignore` excludes is left out, with a note on standard error. A richer, TOML-based config file (`.esaconfig.toml`) covering ignore patterns plus other project-wide settings is a likely follow-up.

### A report for humans: `--report human`

`--report md`/`--report json` are compact, built for scripts, PR comments, and coding agents. `--report sarif` is the interoperable code-scanning format. `--report human` produces a longer, prose-and-tables report meant to be read by a person auditing a repo or subtree: a section per flagged file, each with its findings translated into plain language, followed by a repo-wide "Total evaluation". The report describes the 50 highest-scoring flagged files; see [Limiting the files](#limiting-the-files---top-and---full):

```bash
npx energy-state-analyzer src --report human
```

```text
# Energy State Report

## Score legend

| Score | Severity | Meaning and action | Cyclomatic/cognitive input |
| --- | --- | --- | --- |
| 0.0 | None | No violations found | — |
| 0.1–3.9 | Low | Relatively simple; keep changes small and verify behavior | 1–10 |
| 4.0–6.9 | Medium | Becoming harder to understand and test; simplify branching or nesting | 11–20 |
| 7.0–8.9 | High | Complex and difficult to verify; separate responsibilities and test decisions independently | 21–50 |
| 9.0–10.0 | Critical | Extremely complex; restructure into smaller, independently understandable and testable units | 50+ |

**25 files scanned** — 8 with no findings, 17 flagged

## src/foo.py — High (score 7.8)

- **Cyclomatic complexity**: 1 function scores 34 — score 7.8 (High): complex and difficult to verify; separate responsibilities and test decisions independently.
- **Primitive obsession**: 2 findings (2 medium) — adjacent same-typed values a caller could silently swap without the compiler noticing.

...

## Total evaluation

**Repo score: 7.8 (High)** — driven by the worst file in the scan, `src/foo.py` (complex and difficult to verify; separate responsibilities and test decisions independently).

| Risk | Files |
| --- | --- |
| None | 8 |
| Low | 12 |
| Medium | 3 |
| High | 2 |
| Critical | 0 |

**51 total findings** (1 high, 25 medium, 25 low) — breadth of issues across the scan, independent of peak severity.
```

#### Limiting the files: `--top` and `--full`

A scan of a large codebase can flag thousands of files, and a section for each would bury the evaluation. The human report therefore gives a section to the 50 highest-scoring flagged files and says how many it left out:

```bash
npx energy-state-analyzer . --report human --top 10   # sections for the 10 worst files
npx energy-state-analyzer . --report human --full     # a section for every flagged file
```

```text
_Showing the 50 highest-scoring of 2927 flagged files; the evaluation below counts all of them. Use `--top N` for another number of files or `--full` for every file._
```

The limit decides which sections are printed and nothing else. The file counts, the repo score, the risk table, and the finding totals always cover every scanned file, and the exit code does not change. Of several files with the same score, the first scanned are kept. A scan with no more flagged files than the limit prints in full, as before.

`--top` takes a positive integer. Both flags apply to scan mode with `--report human`; with another format, or with `--base-ref`, they are a usage error (exit `2`) instead of being ignored, and so is giving both. The JSON, Markdown, and SARIF reports are not limited.

The human report uses a **0.0–10.0 complexity and maintainability score**, distinct from the
weighted finding totals in JSON, compact Markdown, and diff reports. It adopts the familiar
[CVSS severity bands](https://www.first.org/cvss/v3.1/specification-document#t5):
None, Low, Medium, High, and Critical. The bands communicate the seriousness of analyzer
findings and pair it with remediation guidance; these are not security vulnerability scores.
Cyclomatic complexity describes independent control-flow paths; cognitive complexity estimates
reading effort. Applying the same numeric curve to them is a reporting heuristic, not evidence
that they measure equivalent effort or establish whether code is testable.

The existing curve uses linear interpolation through `(0, 0.0)`, `(10, 3.9)`, `(20, 6.9)`,
`(50, 8.9)`, and `(100, 10.0)`, capped at 10.0. Other detectors report pattern findings; a file
with only non-complexity findings gets a fixed score from its worst finding (Low 2.0 / Medium
5.0 / High 7.5). Use the severity to tackle the most serious findings first, and the individual
messages to identify what to fix. Verify behavior and re-analyze after each change.

Both the per-file score and the repo-wide "Repo score" are the **maximum** found, not an average. Averaging a file's (or a repo's) scores lets one severely complex function or file hide behind many trivial ones, nine functions at complexity 2 and one at 60 average to about 8 (which itself would still misleadingly read as "Low"), hiding exactly the function most worth fixing. Total finding counts are reported separately as a breadth indicator, deliberately not folded into the same number. Flagged files are listed worst-first.

## Where the cost is: `--hotspots`

A file that scores badly is worth fixing first when it also changes often. `--hotspots` reads the git history and ranks the scanned files by **commits × score**, so the files that cost the most to maintain come first:

```bash
energy-state-analyzer --hotspots                      # the working directory, the last 6 months, the top 20
energy-state-analyzer src --hotspots --since 3.months --top 10
energy-state-analyzer --hotspots --report json        # for scripts and agents
```

```markdown
# Hotspots: Files That Change Often and Score Badly (since `6.months`)

| File | Commits | Score | Hotspot | Top finding |
| --- | ---: | ---: | ---: | --- |
| src/billing/invoice.py | 31 | 27 | 837 | cognitive (high) |
| src/api/routes.ts | 18 | 22 | 396 | parameters (medium) |
```

- **Score** is the additive score of the file now (`1×low + 4×medium + 9×high`). A file with a score of 0 is never a hotspot. **Commits** counts the commits in the window that changed the file, following renames. Lines changed are reported in the JSON and do not rank, so one large generated diff does not outrank a file edited every week.
- `--since <when>` takes what `git log --since` takes (`6.months`, `2025-06-01`); the default is `6.months`. A value `git` reads as the present, which is what it does with one it cannot read at all, is refused: no commit can fall in that window, and a ranking of nothing would read as good news. `--min-commits N` (default 2) is the fewest commits a hotspot needs: a file changed once has no churn to speak of.
- A commit that changes more than `--max-files-per-commit N` files (default 50) is a bulk change, such as a formatting run, and is not counted. So is a commit listed in `.git-blame-ignore-revs`. The report says how many commits were skipped.
- `--top N` and `--full` choose how many hotspots are listed, as for the human report; the JSON's `hotspotsFound` counts all of them.
- Only files with at least `--min-commits` commits in the window are analyzed, as no other can be a hotspot, so a large repository costs what changed in it. A file that did not change enough is not read, and cannot fail the run; an unusable nested `.esaconfig.json` or `.esaignore` still does.
- The paths, `.esaconfig.json`, `.esaignore`, and `--only`/`--disable` work as in a scan. With no path the run covers the working directory. A path above the working directory is ranked too, under the name the scan reports it by (`../billing/invoice.py`), as long as it is in the same repository: history is read from the working directory's repository, so a path in another one is refused (exit `2`). Run the command from inside the repository you want ranked.
- It reads history, so a shallow clone is refused: in GitHub Actions use `fetch-depth: 0` on `actions/checkout`.
- A hotspots run reports and never fails: the exit code is `0` unless the run itself fails. It cannot be combined with `--base-ref`, `--fail-on`, or `--report sarif`.

## Code written more than once: `--duplicates`

`--duplicates` compares the files of a run with each other and lists the code that occurs in several places and differs only in the names and literals it uses:

```bash
energy-state-analyzer --duplicates                    # the working directory, the top 20 groups
energy-state-analyzer src --duplicates --min-tokens 30 --top 10
energy-state-analyzer --duplicates --report json      # for scripts and agents
```

```markdown
# Duplicates: Code Written More Than Once

## 1. 3 copies of 49 tokens, differing in 1 name

- `src/billing/invoice.py:21-25`
- `src/billing/refund.py:97-101`
- `src/orders/receipt.py:128-132`

Differs in:

  - `invoice`, `refund`, `receipt`
```

- A copy is a piece of syntax tree with the same shape as another: the same keywords, operators, and structure, with names and literals used in the same pattern. `a = b + b` and `x = y + y` are copies; `x = y + z` is not, and neither is a copy with a statement added or removed. Comments, formatting, and a documentation string (a statement that is only a string, without code in it) do not matter.
- A copy can also be a run of statements: two or more that follow each other in a block, such as three lines repeated in the middle of functions that otherwise differ. The longest run that repeats is listed, and two runs that share only some statements are listed both. The declarations at the top of a file are not read as a run.
- A group needs at least `--min-copies N` copies (default 3) of at least `--min-tokens N` tokens each (default 30). Two pieces that look alike may do so by coincidence; a third is the evidence that one decision was written several times.
- Groups are ordered by how much code they repeat: the tokens of every copy but one. When a whole function is copied, the statements inside it are not listed again.
- **Differs in** lists, for each name that is not the same in every copy, what the copies call it. One or two differences mean a shared function would take one or two parameters. Many differences mean the copies share a shape and little else, and are often better left alone.
- Imports are not compared. Test files and the test scopes inside other files are not compared either, unless `--include-test-files` is given.
- A signature is not a copy. What a function takes is decided by what calls it, so functions with the same parameters, types, or bounds are not listed for that, and neither is a function declared without a body, as in an interface, a trait, or a header; their bodies are compared like any other code. A signature adds nothing to the size of a copy either: a function is as large as its body, so one-line functions that take the same parameters are not listed however long their signatures are, and a function that is written twice is listed by the lines of its body. A default value belongs to the signature. What a constructor does before its body, the member initializers of a C++ constructor or the call of a base constructor in C# and Kotlin, is compared like the body. In the same way a Rust `impl Trait for Type` is not a copy, since no two types can share it.
- The files compared are the files the run names, and nothing decides where a project ends: a run in a subdirectory compares that subdirectory. Pieces are compared within one language.
- `--top N` and `--full` choose how many groups are listed; the JSON's `groupsFound` counts all of them.
- `--with-duplicates` adds the list to a scan, so that one run gives both: `energy-state-analyzer src --with-duplicates`. The scan is what it is without the flag, with the same findings, scores, and exit code; the duplicates fail nothing. In JSON the list is the `duplicates` member of the scan's report, and in Markdown and a human report it is a section after the scan. It holds the 20 groups that repeat the most, since `--top` and `--full` there are about the files of a human report. `--min-tokens` and `--min-copies` apply, and `--report sarif` is refused.
- The paths, `.esaconfig.json`, and `.esaignore` work as in a scan. With no path the run covers the working directory.
- A duplicates run reports and never fails, and adds nothing to a file's score: the exit code is `0` unless the run itself fails. It cannot be combined with `--base-ref`, `--hotspots`, `--fail-on`, or `--report sarif`.

## Findings in an editor: `--lsp`

`--lsp` runs the analyzer as a server of the [Language Server Protocol](https://microsoft.github.io/language-server-protocol/), for an editor other than VS Code, which has [its own extension](../README.md). The editor starts the command, sends the text of each open document as it changes, and shows the findings it gets back among its other diagnostics:

```bash
energy-state-analyzer --lsp
```

Zed needs no setup of this kind: [its extension](../editors/zed/README.md) starts the command. The command talks to the editor on standard input and output and takes no other argument. Point the editor's language-server settings at it for the [supported file suffixes](#supported-file-suffixes). In Helix, for one, in `languages.toml`:

```toml
[language-server.energy-state-analyzer]
command = "energy-state-analyzer"
args = ["--lsp"]

[[language]]
name = "python"
language-servers = ["pylsp", "energy-state-analyzer"]
```

- A document gets the findings a scan started in its workspace folder reports for that file: the same `.esaconfig.json`, [nested projects](configuration.md#discovery), and `.esaignore`. A file in a dependency or build directory the scan skips, such as `node_modules` or `.venv`, gets none. Settings come from those files; the server reads no flags.
- The workspace folders are the ones the editor names when it starts the server, or else its one root, and the server follows folders added and removed afterwards. A document in no folder is analyzed from its own directory.
- High findings are errors, medium ones warnings, and low ones information. Each carries its rule's identifier (`ESA006`) and a link to the rule's page.
- A change to `.esaconfig.json` or `.esaignore` is applied to the open documents at once in an editor that reports changed files, and otherwise at the next edit of each document.
- A configuration or `.esaignore` that cannot be used is shown as one error at the top of the document, and not as a document without findings.
- The server gives diagnostics only. Reports, `--base-ref`, and `--hotspots` stay on the command line, and it does not analyze a document that is not a file on disk, such as an unsaved new buffer.

## Diffing a PR against a base branch

`--base-ref <ref>` compares the current working tree against a git ref, so a GitHub Actions job can report changes in weighted finding scores relative to its base branch:

```bash
npx energy-state-analyzer --base-ref origin/main --report md
```

With no path arguments, changed files are discovered via `git diff --name-only --relative <ref>...HEAD`; pass explicit paths to override that. A path is read as a scan reads it: a directory stands for the supported files beneath it and a wildcard for the files it matches, and each file is listed once, in report order, under its path from the working directory. Run inside a subdirectory of the repository, it compares the changed files beneath that directory, and paths are read and reported relative to it. Each file's pre-PR content is read with `git show <ref>:<path>` and re-analyzed in memory, a file that doesn't exist at the base ref (new file, or a rename `git diff` didn't resolve) is reported as `new` rather than erroring out.

The base ref is checked before any file is read. A ref that names no commit, a directory outside a repository, and a `git` that cannot be started fail the run (exit `3`) and print no comparison, with or without path arguments.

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

The line under the heading answers the question. Rises and falls are never added together: a file that scores 10 worse is not offset by another that scores 10 better, and one file that rises by 1 is not a win because ten others fall by 10. Only rises answer "No" with their total, only falls answer "Yes", and both read "Mixed" with both totals and the largest rise, which shows how concentrated the cost is. No change in any file reads "Unchanged", since zero is not an improvement. A new file is not counted, and a PR that changes no analyzable file gets a sentence instead of an empty table. The run still exits `1` when any file rose, whatever the verdict says.

The last line gives the **total score**: the sum of the scores of every file a scan of the working directory covers, and what this PR did to it. It is not part of the verdict and never changes the exit code. A team that only stops pull requests from rising can sit at a high total for good, because each comparison reads zero; the total keeps that visible. The base total is computed from the head total and the changed files, so no second scan is made: a deleted file is taken back in, a rename changes nothing, and a path the scan skips (`node_modules`, `dist`, `target`, `.esaignore`) is in neither total. Run from a subdirectory of a monorepo, the total covers that subdirectory alone: files, changes, and deletions elsewhere are in neither total. A comparison that names its own paths, and `--report json`, give no total.

Single-file and scan modes exit `1` for any medium/high-severity violation (`0` otherwise); [`--fail-on`](#choosing-what-fails-the-run---fail-on) moves that line.
Diff mode exits `1` for a score regression in a changed file relative to its base revision, so pre-existing
debt and new files are reported without blocking the PR. Single-file scans use the same default
JSON report as directory scans.
