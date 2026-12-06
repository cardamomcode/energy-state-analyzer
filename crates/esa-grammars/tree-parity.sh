#!/bin/sh
# Check that the native grammars in esa-grammars parse like the bundled WebAssembly grammars.
#
# Parses every supported source file in the repository, plus four broken variants of every analyzer
# fixture, with both and compares the outlines of the trees. Run from the repository root; needs
# `npm install` for web-tree-sitter. Exits 0 when every tree is identical, 1 otherwise.
set -eu

work=target/tree-parity
rm -rf "$work"
mkdir -p "$work"

cargo build --quiet --release -p esa-grammars --bin esa-trees
trees=target/release/esa-trees

"$trees" list src/test/fixtures | "$trees" break "$work/broken"
"$trees" list src tests cli crates "$work/broken" > "$work/files.tsv"

"$trees" dump "$work/native" < "$work/files.tsv"
node crates/esa-grammars/dump-wasm.mjs "$work/wasm" < "$work/files.tsv"

if diff -r "$work/native" "$work/wasm" > "$work/differences.txt"; then
  echo "tree parity: every tree is identical"
else
  echo "tree parity: native and WebAssembly trees differ; see $work/differences.txt" >&2
  grep -c '^diff -r\|^Only in' "$work/differences.txt" | sed 's/$/ files differ/' >&2
  head -40 "$work/differences.txt" >&2
  exit 1
fi
