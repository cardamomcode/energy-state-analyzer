#!/bin/sh
# Installs the main npm package on a machine no platform package fits, such as Alpine Linux, and
# checks that the command runs the WebAssembly build.
#
#   npm/check-musl.sh <main package tarball>
#
# Run from the repository root; it analyzes crates/esa-core/src as its sample. POSIX sh, for
# BusyBox.
#
# invariant: npm installs no platform package here, the command still analyzes, and asking for
# the native analyzer is an error.
set -eu

tarball="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
root="$(pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "check-musl: $1" >&2; exit 1; }

cd "$work"
npm init --yes >/dev/null
npm install --silent --no-audit --no-fund "$tarball"
command="$work/node_modules/.bin/energy-state-analyzer"

installed="$(ls node_modules | grep -c '^energy-state-analyzer-' || true)"
[ "$installed" -eq 0 ] || fail "npm installed a platform package: $(ls node_modules)"

version="$(node -p "require('$root/package.json').version")"
[ "$("$command" --version)" = "$version" ] || fail "the command reports the wrong version"

if ENERGY_STATE_ANALYZER_ENGINE=native "$command" --version >/dev/null 2>&1; then
  fail "the native analyzer ran although no platform package is installed"
fi

# A strict configuration makes the sample report findings.
printf '{"parameterCount":{"mediumThreshold":1,"highThreshold":2}}\n' > strict.json
status=0
"$command" "$root/crates/esa-core/src" --config strict.json > report.json || status=$?
[ "$status" -eq 1 ] || fail "the command exited $status, expected 1 for findings"
findings="$(node -p "JSON.parse(require('fs').readFileSync('report.json', 'utf8')).files.length")"
[ "$findings" -gt 0 ] || fail "the report names no file"

echo "check-musl: the WebAssembly build analyzes ($findings files with findings)"
