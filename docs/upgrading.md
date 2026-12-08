# Upgrading

## Upgrading to 2.0

One rule, [Oversized Block](detectors/oversized-block.md) (`oversized-block`, ESA019), replaces the
three rules about `try` constructs: Broad Protected Scope (`error-shadowing`), Recovery Dominance
(`recovery-dominance`), and Oversized Recovery Block (`oversized-recovery-block`). It measures every
nested block in steps: a match arm, an `if` branch, a loop body, a `try` body, a handler, a cleanup
body, and an anonymous function.

### Check these before you upgrade to 2.0

**Remove `errorShadowing` from `.esaconfig.json`.** The section is no longer read, and a file that
still has it is rejected as having an unknown key. The thresholds of the new rule are
`oversizedBlock.lowThreshold`, `mediumThreshold`, and `highThreshold` (`10`, `15`, `25` steps).

**Replace the three names in `--only` and `--disable`.** `error-shadowing`, `recovery-dominance`, and
`oversized-recovery-block` are no longer rule names. Use `oversized-block`.

**Replace the three editor settings.** `energyStateAnalyzer.errorShadowing.enabled`,
`recoveryDominance.enabled`, and `oversizedRecoveryBlock.enabled` are gone. Use
`energyStateAnalyzer.oversizedBlock.enabled`.

**Scripts that test for exit code `1` to detect a failure.** A run that cannot analyze now exits `3`.
Before 2.0 an unreadable file, a failed `git` command, or an unknown `--base-ref` exited `1`, the same
code as a blocking finding. Exit `1` now means only a finding (or, in diff mode, a worsened file), and
`2` still means a usage or configuration error. A CI step that treats any non-zero code as a failure
needs no change. One that treats `1` as "findings, carry on" and anything else as an error now sees a
failure as `3` and stops, as it should. See [Command-line usage](cli.md).

**Windows: reported paths use `/`.** The JSON, Markdown and human reports named a file `src\a.py` on
Windows, while SARIF used `/`. Every report now uses `/`, so a report is the same on every platform. A
script that splits or matches Windows paths from a report needs to expect `/`. Paths in error messages
about a file on disk are still spelled as the platform spells them.

**`--report sarif` with `--base-ref` is a usage error.** SARIF has no form for a comparison, and the
CLI used to print the JSON comparison instead. It now exits `2`. Use `--report json` for the
comparison as JSON, or leave `--report` out for the Markdown table.

**Stored SARIF baselines.** Findings with the ids ESA013, ESA016, and ESA017 no longer appear. The
ids are retired and are not given to another rule.

### Changes you will see in reports from 2.0

- A long match arm, `if` branch, loop body, or anonymous function is reported, from 11 steps on at
  low energy.
- A long `try` body is reported whatever its share of the function. Before, it was reported only
  when it was at least half of the function.
- A small function that is mostly `try` or mostly recovery is no longer reported.
- An Erlang function of several clauses is one function. Its cyclomatic and cognitive complexity add
  up over its clauses, so a function that dispatches by clause can now report high complexity. It
  is reported once, at its first clause, for its parameter count, and it counts once toward function
  sprawl. Clauses with the same name and the same number of arguments, next to each other, are one
  function. Expect new findings and fewer parameter findings in Erlang code, and a score that is not
  comparable with a 1.x baseline.
- A handler is measured in steps and no longer in lines, and from 11 steps on, where the limit was
  20 lines.

### What keeps working

An `esa-ignore: error-shadowing`, `recovery-dominance`, or `oversized-recovery-block` comment still
marks a deliberate exception: each name suppresses `oversized-block`. Where the new rule has no
finding, the comment suppresses nothing and is reported as an unused `esa-ignore`; a small function
that was mostly `try` is such a case. Remove those comments.

## Upgrading to 1.0

Most of what changed between 0.25 and 1.0 removes findings. A few changes need action, because a
configuration file, an ignore file, or a suppression comment that worked before now behaves differently.

### Check these before you upgrade

**`.esaconfig.json` is validated.** An unknown key or a value of the wrong type is now an error: the CLI
exits `2` and the editor shows a notification. Before 1.0 such keys and values were accepted without a
message, so a misspelled key left its default in force. Run the CLI once after upgrading; the message
names every offending key. See [Validation](configuration.md#validation).

**`.esaignore` patterns that start with `*` now match.** A pattern such as `*.generated.ts` or
`*.stories.tsx` excluded nothing before 1.0, although the documentation showed it as an example. It now
excludes every file whose name ends that way. If you listed such files one by one as a workaround, you can
remove the list. If you had a leading-star pattern you never noticed was ignored, files will drop out of
your reports.

**`esa-ignore: coherence` comments may need to move.** An import finding is now reported on the import that
causes it: the first import from the widest module for member fan-out, the first wildcard import for scope
pollution, and the first import in the file for import breadth. Before 1.0 all of them sat on the last
import. A line-scoped `esa-ignore: coherence` comment written for the old position no longer matches. The
finding comes back, and the comment is reported as an unused directive. Move the comment to the line the
finding now names.

### Changes you will see in reports

**Fewer file-coherence findings.** The detector no longer reports:

- a test file for its long test functions, helper classes, or large test classes; test files are judged on
  their imports only, and so are Rust inline test modules
- imports from the language's standard library as import breadth
- a module whose functions call one another, or mostly work on one type, as a grab-bag
- built-in types such as `string` and `int` as "unrelated types"
- a documented function as large: function size counts lines that carry code, not comments, blank lines,
  or docstrings
- overloads, nested functions, and repeated function-local imports more than once

A baseline or dashboard that tracks finding counts will show a drop that is not a change in your code.

**One file can carry several import findings.** Member fan-out, scope pollution, and import breadth are
separate findings. Before 1.0 only the first of them was reported, which hid the others until it was fixed.

**Coherence messages changed.** They now name their evidence: the groups of functions that never reference
one another, the most-used types, the longest functions, the parent modules that supply most imports. A
script that matches on message text needs updating; the rule id and finding type are unchanged.

**Files with syntax errors are reported.** A file the parser could not read completely gets one
low-severity `syntax-error` finding (ESA018). Low severity does not fail a scan unless you pass
`--fail-on low`. See [Syntax errors](detectors/syntax-errors.md).

### Workarounds you can remove

**Piped reports are complete.** Before 1.0 a report larger than 64 KB could be cut off when written to a
pipe, leaving invalid JSON. If you split scans into several runs or wrote reports to a temporary file to
avoid that, you no longer need to.

### New options

- `--fail-on` chooses the lowest severity that fails a scan, and `--only` / `--disable` run a subset of
  rules. See [Command-line usage](cli.md).
- `coherence.countTypeOnlyImports` lets a TypeScript project leave `import type` statements out of import
  breadth and member fan-out. See [Configuration](configuration.md).
