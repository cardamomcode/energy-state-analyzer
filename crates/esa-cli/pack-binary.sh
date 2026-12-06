#!/usr/bin/env bash
# Packs the native analyzer built for one Rust target into a release archive, after trying it.
#
#   crates/esa-cli/pack-binary.sh <rust target>
#
# Expects `cargo build --profile dist -p esa-cli --target <rust target>` to have run. Writes
# target/dist-archives/esa-<rust target>.tar.gz (.zip for Windows) and a .sha256 file beside it.
# The archive holds the binary, the license, and the licenses and notices of the grammars
# compiled into it.
#
# decision: the binary is run before it is packed, so an archive never holds one that does not
# start. It must report the version in package.json and find nothing in crates/.
set -euo pipefail

target="${1:?usage: pack-binary.sh <rust target>}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

case "$target" in
  *windows*) binary="esa.exe" ;;
  *) binary="esa" ;;
esac
built="target/$target/dist/$binary"

expected="$(sed -n 's/^  "version": "\(.*\)",$/\1/p' package.json)"
reported="$("$built" --version | tr -d '\r')"
if [ "$reported" != "$expected" ]; then
  echo "pack-binary: $built reports version '$reported', package.json says '$expected'" >&2
  exit 1
fi
"$built" crates --fail-on low >/dev/null

name="esa-$target"
out="target/dist-archives"
stage="$out/$name"
rm -rf "$out"
mkdir -p "$stage/licenses"
cp "$built" LICENSE "$stage/"
cp grammars/*.LICENSE grammars/*.NOTICE.md "$stage/licenses/"

case "$target" in
  *windows*)
    archive="$name.zip"
    (cd "$out" && 7z a -bso0 "$archive" "$name")
    ;;
  *)
    archive="$name.tar.gz"
    tar -C "$out" -czf "$out/$archive" "$name"
    ;;
esac
rm -rf "$stage"

# shasum is what macOS has; sha256sum is what Linux and Git for Windows have.
if command -v sha256sum >/dev/null; then
  (cd "$out" && sha256sum "$archive" > "$archive.sha256")
else
  (cd "$out" && shasum -a 256 "$archive" > "$archive.sha256")
fi
ls -l "$out"
