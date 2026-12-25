# Output parity

`parity/golden/` records what the analyzer prints for a fixed set of runs. The harness in
`crates/esa-parity` runs an analyzer over the same runs and reports every difference. It serves two
purposes:

- a regression suite for the current implementation, across every fixture in every language
- the acceptance test for a second implementation, which matches when its output is the same

## Commands

```bash
just parity                  # build the native analyzer and check it against the golden files
just parity --only python    # check only files under one corpus directory
just parity --case fixtures  # run one case
just parity-bless            # rebuild the native analyzer and rewrite the golden files from it
just command-line-parity     # check standard error, exit codes, and path arguments
just rust-check              # format check, clippy, and unit tests for the harness
```

To check another implementation, give its command after `--`. The command runs inside each case's
corpus directory, so name the program by absolute path:

```bash
just parity -- /absolute/path/to/analyzer
```

The harness exits `0` when every case matches, `1` when a case differs, and `2` when a case could
not be run or the harness was invoked incorrectly. A case that cannot be run does not stop the
others.

## Cases

`cases.json` lists the runs. Each case has:

| Key | Meaning |
| --- | --- |
| `name` | Directory name under `golden/`: lowercase letters, digits, and `-`. |
| `corpus` | Directory, relative to the repository root, the analyzer runs in. |
| `paths` | Scan targets relative to `corpus`: files, directories, or `dir/**/*.ext` wildcards. Defaults to `["."]`. |
| `report` | `json`, `md`, `human`, or `sarif`. |
| `args` | Extra analyzer flags. Defaults to none. |

Every run also passes `--config parity/empty.esaconfig.json`, so built-in defaults apply and a
configuration file above the checkout cannot change a result. `.esaignore` is read from the corpus
directory, which is why the fixtures excluded at the repository root are scanned here.

`src/test/fixtures/.esaconfig.json` is empty and makes that directory a project root. Files there are
then named from it, and not from the checkout, which would make every fixture a test file.

## Golden files

A `json` case is split into one document per reported file, named `<file path>.json`, plus
`_run.json` with the exit code and scan totals. The JSON of a duplicates run (`--duplicates`) is
a list of groups and names no file of its own, so it is stored whole as `duplicates.json`. With
`--with-duplicates` the list is a member of the scan's report and is stored in `_run.json`. A file with no findings has no document; if it gains
one, the check reports the document as unexpected. The other formats are stored as one report
document plus `_run.json` with the exit code.

JSON documents are compared after re-serialization: key order and values must match, string
escaping and number spelling need not. Markdown and human reports are compared byte for byte. In a
SARIF report the analyzer's own version number is replaced by `<version>`, so a release does not
change the golden files.

`--only <dir>` runs the whole-corpus `json` cases on that directory and compares only its
documents. Run totals are left out, because a narrowed run has different totals by construction.
This is how to measure progress one language at a time.

## The analyzer

`crates/esa-cli` builds `esa`, the native analyzer: every rule, for every language, with the four
report formats and diff mode. The golden files are recorded from it.

The case `diff-against-head` runs diff mode (`--base-ref HEAD`) on three fixtures, so it needs a
git checkout. It compares each file with its committed version: an uncommitted edit to one of those
fixtures shows up as a changed score there.

The SARIF report carries the tool's version, which the harness masks. The native analyzer reports
the workspace version from `Cargo.toml`, which a test keeps equal to the version in `package.json`.

## Duplicates

`parity/duplicates/` is the corpus of the cases that run `--duplicates` and `--with-duplicates`.
It holds three files in each of four languages that were written by copying, so that every file
has a whole function the others repeat, a run of statements inside functions that otherwise
differ, and code that looks alike and is no copy: functions that share only their parameters, a
Rust `impl` of a trait, a function whose names repeat in another pattern, imports, a test file,
and test modules. The cases cover the defaults, small pieces in pairs, test files included, a
run over some of the paths, and a scan with the list added.

The files are compared with each other, so adding, removing, or editing one changes what the
others are reported with. Keep the directory apart from `src/test/fixtures/`, where every file
stands alone.

## Command lines

A golden case holds a report, so it cannot hold a run that fails or what a run prints on standard
error. `parity/command-line/` records those: for each of a fixed set of command lines, the exit
code, standard error, and standard output, in one text file. `just command-line-parity` compares
the native analyzer with them, and `just command-line-parity --bless` rewrites them after an
intended change. The runs cover a missing path, an unsupported file, an unknown git ref, mixed
file and directory arguments, wildcards, diff mode, and what the hotspots and duplicates flags
refuse.

Every golden case and most of these runs pass `parity/empty.esaconfig.json`, so no configuration
file on disk takes part. The runs in `parity/projects/` are the exception: that directory is a
project with a nested project, whose `.esaconfig.json` extends the outer one and which has its
own `.esaignore`, and it is scanned from the outside and from the inside without `--config`.

The files are recorded on Linux. On Windows the analyzer reports paths with `\`, except in SARIF
locations, so neither they nor the golden files describe it; CI there runs the unit tests and two
scans (`native-windows` in `.github/workflows/ci.yml`).

`just wasi-parity` runs both checks against the command line built as WebAssembly.

## The WebAssembly modules

`just wasm-parity` builds the core as one WebAssembly module per language (`crates/esa-wasm`) and
compares what the modules report for every fixture with what the native analyzer reports, for the
options of the three whole-corpus `json` cases. The native analyzer is itself checked against the
golden files, so agreement means the modules match them too.

## When a check fails

If the change in output is intended, run `just parity-bless`, review the diff of `parity/golden/`
as part of the change, and commit it. If it is not intended, the diff printed by the check names the
file and the finding that moved.

## Not covered

- Diff mode (`--base-ref`) beyond unchanged files: a changed, new, or deleted file needs a git
  history made for the purpose. Unit tests in `crates/esa-cli/src/diff.rs` build one.
- Most usage and configuration errors (exit code `2`); unit tests in `crates/esa-cli` cover them.
- Output on Windows.
- The VS Code extension.
