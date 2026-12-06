# Output parity

`parity/golden/` records what the analyzer prints for a fixed set of runs. The harness in
`crates/esa-parity` runs an analyzer over the same runs and reports every difference. It serves two
purposes:

- a regression suite for the current implementation, across every fixture in every language
- the acceptance test for a second implementation, which matches when its output is the same

## Commands

```bash
just parity                  # check the Node CLI in dist/ against the golden files
just parity --only python    # check only files under one corpus directory
just parity --case fixtures  # run one case
just parity-bless            # rebuild the CLI and rewrite the golden files from it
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
| `paths` | Scan targets relative to `corpus`. Defaults to `["."]`. |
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

## The native analyzer

`crates/esa-cli` builds `esa`, an incremental Rust port of the analyzer. Every rule is ported, for
Python, TypeScript, TSX, Kotlin, C#, C++, Erlang, and Rust. `just native-parity` checks it against the golden files, once for each
of those languages' fixtures:

- `fixtures` runs every rule at default settings. The fixtures live under a `test` directory, so
  the literal rules skip them here, and coherence reports on imports only, which pins the test-file
  policy.
- `fixtures-include-test-files` adds `--include-test-files`, so the literal rules report.
- `fixtures-strict` also lowers the thresholds until almost every callable is reported.

Together they cover the rules with their hotspots, `esa-ignore` directives, syntax-error findings,
the JSON report, and the scan itself.

No case pins what coherence reports about a production file's functions and classes: every fixture
is under a `test` directory, where those checks do not run. The unit tests in
`crates/esa-core/src/detectors/coherence/tests.rs` cover them.

When a language is ported, add it to the languages `just native-parity` and its CI step check.

A reference feature the port lacks is refused by name, and a file in a language without ported
detectors fails the run, so every other case reports that it could not be run instead of passing
with less analysis.

## When a check fails

If the change in output is intended, run `just parity-bless`, review the diff of `parity/golden/`
as part of the change, and commit it. If it is not intended, the diff printed by the check names the
file and the finding that moved.

## Not covered

- Diff mode (`--base-ref`), which needs a git history to compare against.
- Usage and configuration errors (exit code `2`) and messages on stderr.
- The VS Code extension.
