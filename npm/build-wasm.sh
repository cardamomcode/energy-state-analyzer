#!/bin/sh
# Builds the command line as one WebAssembly (WASI) module, npm/esa.wasm, which the npm command
# runs where no native package fits the machine.
#
#   npm/build-wasm.sh
#
# Needs the Rust target `wasm32-wasip1` (`rustup target add wasm32-wasip1`), a `clang` that can
# emit WebAssembly, and Node. The module is not committed; `npm run bundle` builds it.
set -eu

target=wasm32-wasip1
cd "$(dirname "$0")/.."

# The grammars are C. Rust links its own copy of the WASI C library; what the grammars still
# need to compile is that library's headers, and the subset the tree-sitter-language crate ships
# is enough. `wchar_t` and `static_assert` are what the C++ scanner uses without their headers.
# `-nostdlibinc` keeps the compiler from reaching past those headers into the build machine's
# own C library, which is for another platform.
headers=$(cargo metadata --format-version 1 --filter-platform "$target" | node -e '
  const metadata = JSON.parse(require("fs").readFileSync(0, "utf8"));
  const crate = metadata.packages.find((candidate) => candidate.name === "tree-sitter-language");
  console.log(require("path").join(require("path").dirname(crate.manifest_path), "wasm", "include"));
')
[ -d "$headers" ] || { echo "build-wasm: no C headers at $headers" >&2; exit 1; }

cargo build --quiet --package esa-cli --target "$target" --profile dist \
  --config "env.CFLAGS_wasm32_wasip1=\"-nostdlibinc -I$headers -include stddef.h -Dstatic_assert=_Static_assert\""
cp "target/$target/dist/esa.wasm" npm/esa.wasm
ls -l npm/esa.wasm | awk '{ printf "%6.1f MB  %s\n", $5 / 1048576, $9 }'
