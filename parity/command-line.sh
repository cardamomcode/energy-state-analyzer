#!/bin/sh
# Check what the analyzer prints for command lines the golden cases cannot hold: standard error,
# error exits, mixed path arguments, and wildcards.
#
# Each run's standard output, standard error, and exit code are compared with one recorded file
# in parity/command-line/. Run from the repository root after `cargo build --release -p esa-cli`.
#
#   parity/command-line.sh [--bless] [program]
#
# `--bless` rewrites the recorded files from the native analyzer after an intended change; review
# the diff. `program` names another build to check in the native analyzer's place, such as the
# WebAssembly build's launcher. Exits 0 when every run matches, 1 otherwise.
#
# decision: recorded on Linux and checked on Linux and macOS only. Reported paths use the
# platform's separator, so these files do not describe Windows.
# invariant: the `--base-ref HEAD` runs compare fixtures with their committed versions, so an
# uncommitted edit to one of those fixtures shows up as a difference here.
set -eu

root=$(pwd)
bless=no
if [ "${1:-}" = --bless ]; then
  bless=yes
  shift
fi
under_test="${1:-$root/target/release/esa}"
recorded="$root/parity/command-line"
work="$root/target/command-line-parity"
config="$root/parity/empty.esaconfig.json"
rm -rf "$work"
mkdir -p "$work" "$recorded"

runs=0
differing=0

# Run the analyzer in a corpus directory and compare, or record, everything it prints. `$shown`
# is the command line the recorded file names.
run() {
  name=$1
  corpus=$2
  shift 2
  runs=$((runs + 1))
  status=0
  (cd "$root/$corpus" && "$under_test" "$@") \
    > "$work/stdout" 2> "$work/stderr" || status=$?
  {
    echo "\$ esa $shown"
    echo "exit code $status"
    echo "--- standard error ---"
    cat "$work/stderr"
    echo "--- standard output ---"
    cat "$work/stdout"
  } > "$work/$name.txt"
  if [ "$bless" = yes ]; then
    cp "$work/$name.txt" "$recorded/$name.txt"
  elif ! cmp -s "$recorded/$name.txt" "$work/$name.txt"; then
    differing=$((differing + 1))
    echo "command-line parity: $name differs" >&2
    diff "$recorded/$name.txt" "$work/$name.txt" | head -20 >&2 || true
  fi
}

# With the empty configuration, so that no configuration file on disk takes part. Its path is
# left out of the recorded command line, so a recorded file holds no path of this checkout.
check() {
  name=$1
  corpus=$2
  shift 2
  shown=$*
  run "$name" "$corpus" "$@" --config "$config"
}

# With exactly the given arguments, so that the configuration files on disk take part.
check_as_given() {
  name=$1
  corpus=$2
  shift 2
  shown=$*
  run "$name" "$corpus" "$@"
}

fixtures=src/test/fixtures
scans=tests/scan-fixtures

check report-human $fixtures . --report human
check report-human-top $fixtures . --report human --top 3
check report-human-full $fixtures . --report human --full
check top-needs-human-report $fixtures . --top 3
check top-with-full $fixtures . --report human --top 3 --full
check several-invalid-values $fixtures . --high-nesting x --medium-nesting y --top z --report nope --fail-on wat
check several-unreadable-flags $fixtures . --bogus --report --since
check mixed-paths $fixtures python rust/adapter.rs ./fsharp/CognitiveRules.fs --report human
check wildcard-one-rule $fixtures 'python/**/*.py' --only magic --report md
check repeated-disable $fixtures python/primitive_obsession_nested.py --disable primitive-obsession --disable magic,match-opportunity
check enable-opt-in $fixtures python/impedance_mismatch.py --enable impedance-mismatch --disable magic --report md
check enable-with-only $fixtures python/impedance_mismatch.py --only magic --enable impedance-mismatch
check wildcard-mid-path $fixtures '*/magic_number_spellings.*' --only magic --report md
check missing-file $fixtures missing.py
check unsupported-file $fixtures python/notes.txt python/nesting.py
check diff-two-files $fixtures --base-ref HEAD ./python/cognitive_rules.py rust/adapter.rs
check diff-json $fixtures --base-ref HEAD ./python/cognitive_rules.py --report json
check diff-sarif $fixtures --base-ref HEAD ./python/cognitive_rules.py --report sarif
check diff-unknown-ref $fixtures --base-ref no-such-ref
check diff-unknown-ref-named $fixtures --base-ref no-such-ref python/nesting.py
check diff-option-ref $fixtures --base-ref -p python/nesting.py
check diff-directory $fixtures --base-ref HEAD python/coherence --report md
check diff-wildcard $fixtures --base-ref HEAD 'rust/magic_*.rs' ./rust/magic_string.rs
# The refusals a hotspots run is decided by, which are settled while the arguments are read and
# so depend on neither the history nor the clock. What --hotspots itself prints does depend on
# both, and on the checkout's depth, so it is not recorded here.
check hotspots-with-base-ref $fixtures . --hotspots --base-ref HEAD
check hotspots-with-fail-on $fixtures . --hotspots --fail-on low
check hotspots-report-sarif $fixtures . --hotspots --report sarif
check since-without-hotspots $fixtures . --since 1.week
# What a duplicates run refuses. What it prints is in the golden files.
check duplicates-with-base-ref $fixtures . --duplicates --base-ref HEAD
check duplicates-with-hotspots $fixtures . --duplicates --hotspots
check duplicates-with-fail-on $fixtures . --duplicates --fail-on low
check duplicates-report-sarif $fixtures . --duplicates --report sarif
check duplicates-with-scan-flag $fixtures . --duplicates --with-duplicates
check min-tokens-without-duplicates $fixtures . --min-tokens 40
check min-copies-zero $fixtures . --duplicates --min-copies 0
check with-duplicates-report-sarif $fixtures . --with-duplicates --report sarif
check with-duplicates-with-base-ref $fixtures . --with-duplicates --base-ref HEAD
check several-hotspots-conflicts $fixtures . --hotspots --base-ref HEAD --report sarif --min-commits x
check several-duplicates-conflicts $fixtures . --duplicates --base-ref HEAD --hotspots --min-tokens 0 --min-copies x
check lsp-with-argument $fixtures --lsp .

check scan-wildcards $scans 'ignored-directories/**/*.py' '*.hpp.in'
check scan-wildcard-md $scans 'ignored-directories/**/*.py' --report md

# Configuration files found on disk: parity/projects/ holds a project with a nested project
# whose file extends the outer one and which has its own .esaignore.
projects=parity/projects
check_as_given nested-project-extends $projects . --fail-on low
check_as_given nested-project-from-inside $projects/packages/app . --fail-on low
check_as_given extends-missing-file $projects tool.py --config missing-base.json
check_as_given impedance-mismatch-thresholds $fixtures python/impedance_mismatch.py --only impedance-mismatch --config ../../../parity/impedance-mismatch.esaconfig.json
check_as_given ignored-named-file $projects/packages/app generated/api.py main.py --fail-on low

# An .esaignore with lines that can never exclude a file.
check_as_given ignore-invalid parity/ignore-invalid .

if [ "$bless" = yes ]; then
  echo "command-line parity: recorded $runs runs in parity/command-line/"
elif [ "$differing" -eq 0 ]; then
  echo "command-line parity: $runs runs match"
else
  echo "command-line parity: $differing of $runs runs differ" >&2
  exit 1
fi
