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
just fsharp-parity           # check the F# analyzer in dist/ against the same files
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

## Golden files

A `json` case is split into one document per reported file, named `<file path>.json`, plus
`_run.json` with the exit code and scan totals. A file with no findings has no document; if it gains
one, the check reports the document as unexpected. The other formats are stored as one report
document plus `_run.json` with the exit code.

JSON documents are compared after re-serialization: key order and values must match, string
escaping and number spelling need not. Markdown and human reports are compared byte for byte. In a
SARIF report the analyzer's own version number is replaced by `<version>`, so a release does not
change the golden files.

`--only <dir>` runs the whole-corpus `json` cases on that directory and compares only its
documents. Run totals are left out, because a narrowed run has different totals by construction.
This is how to measure progress one language at a time.

## The two analyzers

`crates/esa-cli` builds `esa`, the native analyzer: every rule, for every language, with the four
report formats and diff mode. The golden files are recorded from it. The F# analyzer in `dist/` is
checked against the same files for as long as it exists (`just fsharp-parity`), and
`just reference-parity` compares what the two print where the golden files cannot: standard error,
error exits, and Windows paths.

The case `diff-against-head` runs diff mode (`--base-ref HEAD`) on three fixtures, so it needs a
git checkout. It compares each file with its committed version: an uncommitted edit to one of those
fixtures shows up as a changed score there.

The SARIF report carries the tool's version, which the harness masks. The native analyzer reports
the workspace version from `Cargo.toml`, which a test keeps equal to the version in `package.json`.

The port implements the whole reference command line; nothing is refused.

## Comparing with the reference directly

`just reference-parity` runs the native analyzer and the reference with the same command lines and
compares standard output, standard error, and the exit code of each run. It covers what the golden
files cannot: error exits, messages on standard error, and Windows.

On Windows both analyzers report paths with `\`, so neither matches the golden files, which were
recorded on Linux. CI runs this comparison there (`native-windows` in `.github/workflows/ci.yml`).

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
- Usage and configuration errors (exit code `2`) and messages on stderr.
- The VS Code extension.
