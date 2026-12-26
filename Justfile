# Justfile for energy-state-analyzer

default:
    @just --list

# Install npm dependencies
install:
    npm install

# Transpile the F# extension with Fable's JavaScript target
fable:
    npm run fable

# Build the extension bundle (dev mode)
build:
    npm run compile

# Rebuild the webpack bundle after an F# transpilation
watch:
    npm run watch

# Check F# formatting
lint:
    npm run lint

# Format F# source and tests in place
format:
    npm run format

# Check F# formatting without writing changes (used by CI)
format-check:
    npm run format-check

# Check markdown formatting (used locally and by CI)
md-lint:
    npm run md-lint

# Run the analyzer against src/ (or supplied paths). Builds the native analyzer first; cargo does
# nothing when it is up to date. With no arguments it scans src; otherwise the remaining args are
# forwarded unchanged to the CLI.
# Examples: `just analyze`, `just analyze tests`, `just analyze --base-ref main --report human`.
analyze *args:
    @cargo build --quiet --release -p esa-cli
    @paths="{{args}}"; [ -z "$paths" ] && paths=src; target/release/esa $paths --enable impedance-mismatch

# Run the F# analyzers (fsharp-analyzers + G-Research rules) over one or more .fsproj. Emits a
# SARIF report per project under fsharp-analyzer-reports/. With no args, it checks src/.
fsharp-analyze *args:
    @paths="{{args}}"; [ -z "$paths" ] && paths=src/EnergyState.fsproj; \
    for p in $paths; do \
      echo ">> restoring $p"; dotnet restore "$p"; \
      mkdir -p fsharp-analyzer-reports; \
      echo ">> analyzing $p"; dotnet msbuild /t:AnalyzeFSharpProject "$p" || true; \
    done

# Transpile and run the F# Scriptorium suite
test:
    npm test

# Compare the analyzer's output over every case in parity/cases.json with parity/golden/: every
# rule in every language, suppressions, syntax errors, the scan, and the report formats. With no
# analyzer named it builds and checks the native analyzer. Arguments are forwarded to the harness.
# Examples: `just parity --only python`, `just parity -- /abs/path/to/other-analyzer`.
parity *args:
    cargo build --quiet --release -p esa-cli
    cargo run --quiet --release -p esa-parity -- check {{args}}

# Rewrite parity/golden/ from the native analyzer after an intended change in its output. Always
# rebuilds first so the golden files cannot come from a stale binary. Review the diff.
parity-bless:
    cargo build --quiet --release -p esa-cli
    cargo run --quiet --release -p esa-parity -- bless

# Check what the native analyzer prints for command lines the golden cases cannot hold: standard
# error, error exits, mixed path arguments, and wildcards. `just command-line-parity --bless`
# rewrites the recorded output after an intended change.
command-line-parity *args:
    cargo build --quiet --release -p esa-cli
    ./parity/command-line.sh {{args}}

# Check the command line built as WebAssembly (npm/esa.wasm, run by npm/cli.js) against every
# golden file and the recorded command lines. Needs `rustup target add wasm32-wasip1`.
wasi-parity:
    ./npm/build-wasm.sh
    ENERGY_STATE_ANALYZER_ENGINE=wasm cargo run --quiet --release -p esa-parity -- check -- "{{justfile_directory()}}/npm/cli.js"
    ENERGY_STATE_ANALYZER_ENGINE=wasm ./parity/command-line.sh "{{justfile_directory()}}/npm/cli.js"

# Build the analysis core as WebAssembly modules, one per language, into target/wasm-modules/.
# Needs `rustup target add wasm32-unknown-unknown` and a clang that can emit WebAssembly.
wasm:
    ./crates/esa-wasm/build-modules.sh

# Check that the WebAssembly modules report what the native analyzer reports for every fixture.
wasm-parity: wasm
    cargo build --quiet --release -p esa-cli
    node crates/esa-wasm/check-modules.mjs

# Unit-test the grammar and module crates built with one language at a time, the shape a
# WebAssembly module ships in. `cargo test` alone only ever builds all eight.
one-language-check:
    #!/bin/sh
    set -eu
    for language in cpp csharp erlang fsharp kotlin python rust typescript; do
        echo "one language: $language"
        cargo test --quiet -p esa-grammars -p esa-core -p esa-wasm --no-default-features --features "$language"
    done

# Format, lint, and unit-test the Rust workspace
rust-check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

# Format, lint, and unit-test the Zed extension, and build it for the target Zed builds it for.
# Needs `rustup target add wasm32-wasip2`. The crate is not a member of the workspace.
zed-check:
    cd editors/zed && cargo fmt --check
    cd editors/zed && cargo clippy --all-targets -- -D warnings
    cd editors/zed && cargo test
    cd editors/zed && cargo build --release --target wasm32-wasip2

# Production build + package into a .vsix via vsce
pack:
    npm run package
    npx @vscode/vsce package --no-dependencies

# Install .NET tools (ShipIt, Fable, Fantomas)
setup:
    dotnet tool restore

# Preview the release PR ShipIt would open/update for commits since the last release
shipit *args:
    dotnet shipit --allow-branch main --skip-invalid-commit {{args}}

# Remove generated bundles, Fable output, and package artifacts
clean:
    rm -rf dist fable-out fable-tests *.vsix
