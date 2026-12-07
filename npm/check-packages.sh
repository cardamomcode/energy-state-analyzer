#!/usr/bin/env bash
# Installs the npm package as a user would, with and without the platform package for this
# machine, and checks the installed command.
#
#   npm/check-packages.sh
#
# Expects `npm run compile` to have built dist/cli.js. Builds the native analyzer for this
# machine and the WebAssembly build, packs the platform package and the main package, and
# installs the tarballs into scratch projects. The main tarball is left in target/npm-check/.
#
# invariant: with the platform package the command runs the native analyzer; without it the
# WebAssembly build; both print the same report as the JavaScript analyzer, and the exit code
# passes through.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
target="$(rustc -vV | sed -n 's/^host: //p')"
work="$(mktemp -d)"
cp package.json "$work/package.json.kept"
trap 'cp "$work/package.json.kept" "$root/package.json"; rm -rf "$work"' EXIT

./npm/build-wasm.sh >/dev/null
cargo build --quiet --profile dist -p esa-cli --target "$target"
./crates/esa-cli/pack-binary.sh "$target" >/dev/null
node npm/build-packages.mjs target/dist-archives "$work/packages" 2>/dev/null
platform_folder="$(ls -d "$work"/packages/*/)"
(cd "$platform_folder" && npm pack --silent --pack-destination "$work" >/dev/null)

# The main package as released: with the platform packages as optional dependencies.
node npm/build-packages.mjs --add-dependencies
npm pack --silent --pack-destination "$work" >/dev/null
cp "$work/package.json.kept" package.json
version="$(node -p "require('./package.json').version")"
main_tarball="$work/energy-state-analyzer-$version.tgz"
platform_tarball="$(ls "$work"/energy-state-analyzer-*-*-"$version".tgz)"

install() { # <project folder> <tarball>...
  mkdir -p "$1"
  (cd "$1" && npm init --yes >/dev/null && shift && npm install --silent --no-audit --no-fund "$@")
}

# decision: the main package is installed with --omit=optional where no platform package should
# be present, because the optional dependencies name versions the registry may not hold yet.
install "$work/with" "$platform_tarball" "$main_tarball" --omit=optional
install "$work/without" "$main_tarball" --omit=optional

sample="$root/crates/esa-core/src"
run() { # <project folder> <arguments>...
  (cd "$1" && shift && ./node_modules/.bin/energy-state-analyzer "$@")
}
fail() { echo "check-packages: $1" >&2; exit 1; }

[ "$(run "$work/with" --version)" = "$version" ] || fail "the native command reports the wrong version"
[ "$(run "$work/without" --version)" = "$version" ] || fail "the WebAssembly command reports the wrong version"
[ "$(ENERGY_STATE_ANALYZER_ENGINE=wasm run "$work/with" --version)" = "$version" ] \
  || fail "the WebAssembly analyzer did not run beside the platform package"

ENERGY_STATE_ANALYZER_ENGINE=native run "$work/with" --version >/dev/null \
  || fail "the platform package is installed but the native analyzer did not run"
if ENERGY_STATE_ANALYZER_ENGINE=native run "$work/without" --version >/dev/null 2>&1; then
  fail "the native analyzer ran without its platform package"
fi

# A strict configuration makes the sample report findings, so the reports are not empty and the
# exit code is not zero.
printf '{"parameterCount":{"mediumThreshold":1,"highThreshold":2}}\n' > "$work/strict.json"
native_status=0; fallback_status=0
run "$work/with" "$sample" --config "$work/strict.json" > "$work/native.json" || native_status=$?
# The WebAssembly build is given the configuration by a relative path: it has no working
# directory of its own, and must read the path from the one the launcher passes.
cp "$work/strict.json" "$work/without/strict.json"
run "$work/without" "$sample" --config strict.json > "$work/fallback.json" || fallback_status=$?
[ -s "$work/native.json" ] || fail "the native command printed no report"
cmp -s "$work/native.json" "$work/fallback.json" || fail "the native and WebAssembly reports differ"
[ "$native_status" -eq 1 ] || fail "the native command exited $native_status, expected 1 for findings"
[ "$fallback_status" -eq 1 ] || fail "the WebAssembly command exited $fallback_status, expected 1 for findings"
ENERGY_STATE_ANALYZER_ENGINE=javascript run "$work/with" "$sample" --config "$work/strict.json" \
  > "$work/forced.json" || true
cmp -s "$work/forced.json" "$work/native.json" || fail "forcing the JavaScript analyzer changed the report"

optional="$(tar -xzOf "$main_tarball" package/package.json | node -p "Object.keys(JSON.parse(require('fs').readFileSync(0)).optionalDependencies).length")"
[ "$optional" -eq 6 ] || fail "the packed main package names $optional platform packages, expected 6"

mkdir -p target/npm-check
cp "$main_tarball" target/npm-check/

echo "check-packages: the native, WebAssembly, and JavaScript commands agree ($target)"
