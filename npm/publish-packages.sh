#!/usr/bin/env bash
# Publishes the platform packages and then the main npm package.
#
#   npm/publish-packages.sh <packages directory> [npm publish arguments...]
#
# <packages directory> is the output of npm/build-packages.mjs. Extra arguments go to every
# `npm publish`; `--dry-run` shows what would be published and publishes nothing. Expects to run
# on a release runner: it rewrites package.json (the optional dependencies) and leaves it so.
#
# decision: the platform packages go first, so the main package never names a version of one
# that is about to appear. A platform package that cannot be published does not stop the others
# or the main package, whose command falls back to the JavaScript analyzer; the script then
# fails at the end, naming what is missing.
# decision: a version already in the registry is skipped, so a re-run after a partial failure
# publishes only what is missing.
set -euo pipefail

packages="${1:?usage: publish-packages.sh <packages directory> [npm publish arguments...]}"
shift
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(node -p "require('./package.json').version")"
main="$(node -p "require('./package.json').name")"

published() { # <package name>
  [ "$(npm view "$1@$version" version 2>/dev/null)" = "$version" ]
}

failed=""
expected="$(node -p "require('./npm/platforms.json').map(p => '$main-' + p.os + '-' + p.cpu).join(' ')")"
for name in $expected; do
  if published "$name"; then
    echo "publish-packages: $name@$version is already published"
  elif [ ! -d "$packages/$name" ]; then
    echo "publish-packages: $name was not built" >&2
    failed="$failed $name"
  elif ! (cd "$packages/$name" && npm publish "$@"); then
    echo "publish-packages: could not publish $name" >&2
    failed="$failed $name"
  fi
done

if published "$main"; then
  echo "publish-packages: $main@$version is already published"
else
  node npm/build-packages.mjs --add-dependencies
  npm publish "$@"
fi

if [ -n "$failed" ]; then
  echo "publish-packages: not published:$failed" >&2
  echo "publish-packages: see 'Native npm packages' in RELEASING.md, then re-run this job" >&2
  exit 1
fi
