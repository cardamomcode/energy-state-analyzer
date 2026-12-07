#!/bin/sh
# Check that the native analyzer and the reference print the same bytes on this platform.
#
# The golden files record the reference's output on Linux. Reported paths use the platform's
# separator, so on Windows neither analyzer matches them; this script compares the two analyzers
# with each other instead: standard output, standard error, and the exit code of each run.
# Run from the repository root after `npm run compile` and `cargo build --release -p esa-cli`.
# An argument names another program to check in the native analyzer's place, such as the
# WebAssembly build's launcher.
# Exits 0 when every run is identical, 1 otherwise.
set -eu

root=$(pwd)
under_test="${1:-$root/target/release/esa}"
work="$root/target/reference-parity"
config="$root/parity/empty.esaconfig.json"
rm -rf "$work"
mkdir -p "$work"

# The separator a wildcard is split at is the platform's own.
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) sep='\' ;;
  *) sep='/' ;;
esac

runs=0
differing=0

# Run both analyzers in a corpus directory with the same arguments and compare what they print.
compare() {
  corpus=$1
  shift
  runs=$((runs + 1))
  for analyzer in reference native; do
    if [ "$analyzer" = reference ]; then
      set -- node "$root/dist/cli.js" "$@"
    else
      shift 2
      set -- "$under_test" "$@"
    fi
    status=0
    (cd "$root/$corpus" && "$@" --config "$config") \
      > "$work/$analyzer.out" 2> "$work/$analyzer.err" || status=$?
    echo "exit code $status" >> "$work/$analyzer.out"
  done
  shift
  if cmp -s "$work/reference.out" "$work/native.out" \
    && cmp -s "$work/reference.err" "$work/native.err"; then
    return
  fi
  differing=$((differing + 1))
  echo "reference parity: outputs differ in $corpus for: $*" >&2
  diff "$work/reference.out" "$work/native.out" | head -20 >&2 || true
  diff "$work/reference.err" "$work/native.err" | head -20 >&2 || true
}

fixtures=src/test/fixtures
scans=tests/scan-fixtures

compare $fixtures .
compare $fixtures . --include-test-files
compare $fixtures . --fail-on high --medium-nesting 2 --medium-cyclomatic 4 --medium-cognitive 5
compare $fixtures . --report md
compare $fixtures . --report human
compare $fixtures . --report sarif
compare $fixtures python rust/adapter.rs ./fsharp/CognitiveRules.fs --report human
compare $fixtures "python${sep}**${sep}*.py" --only magic
compare $fixtures missing.py
compare $fixtures python/notes.txt python
compare $fixtures --base-ref HEAD ./python/cognitive_rules.py rust/adapter.rs
compare $fixtures --base-ref HEAD ./python/cognitive_rules.py --report json
compare $fixtures --base-ref no-such-ref
compare $scans .
compare $scans "ignored-directories${sep}**${sep}*.py" "*.hpp.in"
compare $scans 'ignored-directories/**/*.py' --report md

if [ "$differing" -eq 0 ]; then
  echo "reference parity: $runs runs are identical"
else
  echo "reference parity: $differing of $runs runs differ" >&2
  exit 1
fi
