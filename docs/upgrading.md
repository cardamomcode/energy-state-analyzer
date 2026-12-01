# Upgrading to 1.0

Most of what changed between 0.25 and 1.0 removes findings. A few changes need action, because a
configuration file, an ignore file, or a suppression comment that worked before now behaves differently.

## Check these before you upgrade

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

## Changes you will see in reports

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

## Workarounds you can remove

**Piped reports are complete.** Before 1.0 a report larger than 64 KB could be cut off when written to a
pipe, leaving invalid JSON. If you split scans into several runs or wrote reports to a temporary file to
avoid that, you no longer need to.

## New options

- `--fail-on` chooses the lowest severity that fails a scan, and `--only` / `--disable` run a subset of
  rules. See [Command-line usage](cli.md).
- `coherence.countTypeOnlyImports` lets a TypeScript project leave `import type` statements out of import
  breadth and member fan-out. See [Configuration](configuration.md).
