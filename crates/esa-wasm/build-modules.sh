#!/bin/sh
# Build the analysis core as WebAssembly modules, one per language, into target/wasm-modules/.
#
# Each module holds the core and one grammar, so a host loads only the languages it meets. One more
# module, `hotspots`, holds no grammar: it reads git history for the editor's hotspots view.
# Run from the repository root. Needs the Rust target `wasm32-unknown-unknown`
# (`rustup target add wasm32-unknown-unknown`), a `clang` that can emit WebAssembly, and Node.
set -eu

target=wasm32-unknown-unknown
out=target/wasm-modules
languages="cpp csharp erlang fsharp kotlin python rust typescript"
modules="$languages hotspots"

# The grammars are C, and this target has no C library. The tree-sitter runtime links the subset
# the grammars use; what the grammars still need to compile is its headers, which the
# tree-sitter-language crate ships.
headers=$(cargo metadata --format-version 1 --filter-platform "$target" | node -e '
  const metadata = JSON.parse(require("fs").readFileSync(0, "utf8"));
  const crate = metadata.packages.find((candidate) => candidate.name === "tree-sitter-language");
  console.log(require("path").join(require("path").dirname(crate.manifest_path), "wasm", "include"));
')
[ -d "$headers" ] || { echo "build-modules: no C headers at $headers" >&2; exit 1; }

# Grammar crates differ in how far they support this target, so three things are set from here:
# - the header path, for the crates that do not ask for it themselves;
# - `wchar_t` and `static_assert`, which the C++ scanner uses without their headers;
# - an empty C library source directory, for the crates that would otherwise compile a second
#   copy of what the runtime already links.
cflags="-I$headers -include stddef.h -Dstatic_assert=_Static_assert"
empty_libc="$(pwd)/crates/esa-wasm/empty-libc"

# Apple's `ar` silently drops WebAssembly objects, leaving empty archives and "undefined symbol"
# link errors. Use an LLVM `ar` when there is one: Homebrew's `llvm`, or the `llvm-tools` rustup
# component (`rustup component add llvm-tools`). GNU `ar`, as on Linux, needs no help.
if [ "$(uname -s)" = Darwin ] && [ -z "${AR_wasm32_unknown_unknown:-}" ]; then
  llvm_ar=$(command -v llvm-ar || true)
  [ -n "$llvm_ar" ] || llvm_ar=$(ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-ar 2>/dev/null | head -n 1 || true)
  [ -n "$llvm_ar" ] || { echo "build-modules: on macOS this needs llvm-ar (rustup component add llvm-tools)" >&2; exit 1; }
  export AR_wasm32_unknown_unknown="$llvm_ar"
fi

mkdir -p "$out"
for module in $modules; do
  cargo build --quiet --package esa-wasm --target "$target" --profile wasm \
    --no-default-features --features "$module" \
    --config "target.$target.tree-sitter-language.wasm-headers=\"$headers\"" \
    --config "target.$target.tree-sitter-language.wasm-src=\"$empty_libc\"" \
    --config "env.CFLAGS_wasm32_unknown_unknown=\"$cflags\""
  cp "target/$target/wasm/esa_wasm.wasm" "$out/esa-$module.wasm"
done

ls -l "$out"/esa-*.wasm | awk '{ printf "%6.1f MB  %s\n", $5 / 1048576, $9 }'
