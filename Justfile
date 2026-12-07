# Justfile for energy-state-analyzer

default:
    @just --list

# Install npm dependencies
install:
    npm install

# Transpile the F# extension and CLI entries with Fable's JavaScript target
fable:
    npm run fable

# Build the extension and CLI bundles (dev mode)
build:
    npm run compile

# Rebuild the webpack bundles after an F# transpilation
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

# Extract and check the two source-embedded contracts with the ADC tool and pinned Lean version.
# Pass the path to another checkout's tools/leanify.py when ADC is not a sibling repository.
lean-check leanify="../adc/tools/leanify.py":
    mkdir -p .lean-out
    python3 "{{leanify}}" src/Core/Context.fs .lean-out/Context.lean --check
    python3 "{{leanify}}" src/Core/Detectors/Cyclomatic.fs .lean-out/Cyclomatic.lean --check

# Run the F# analyzer against src/ (or supplied paths). Rebuilds the webpack bundles only when dist/
# is missing; otherwise it reuses the existing bundle so per-file checks stay near-instant. With no
# arguments it scans src; otherwise the remaining args are forwarded unchanged to the CLI.
# Examples: `just analyze`, `just analyze tests`, `just analyze --base-ref main --report human`.
analyze *args:
    @if [ ! -d dist ]; then echo "just analyze: rebuilding before analysis…"; npm run compile; fi
    @paths="{{args}}"; [ -z "$paths" ] && paths=src; npm run analyze -- $paths

# Run the F# analyzers (fsharp-analyzers + G-Research rules) over one or more .fsproj. Emits a
# SARIF report per project under fsharp-analyzer-reports/. With no args, it
# checks src/. Examples: `just fsharp-analyze`, `just fsharp-analyze src/EnergyState.fsproj cli/
# EnergyState.Cli.fsproj`.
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

# Compare the analyzer's output over every case in parity/cases.json with parity/golden/. With no
# arguments it checks the Node CLI in dist/ (rebuilt only when missing). Arguments are forwarded to
# the harness. Examples: `just parity --only python`,
# `just parity -- /abs/path/to/other-analyzer`.
parity *args:
    @if [ ! -d dist ]; then echo "just parity: building the CLI first…"; npm run compile; fi
    cargo run --quiet --release -p esa-parity -- check {{args}}

# Rewrite parity/golden/ from the current Node CLI after an intended change in analyzer output.
# Always rebuilds first so the golden files cannot come from a stale bundle. Review the diff.
parity-bless:
    npm run compile
    cargo run --quiet --release -p esa-parity -- bless

# Check the native analyzer (crates/esa-cli) against every golden file: every rule in every
# language, suppressions, syntax errors, the scan, and the four report formats.
native-parity:
    cargo build --quiet --release -p esa-cli
    cargo run --quiet --release -p esa-parity -- check -- "{{justfile_directory()}}/target/release/esa"

# Check that the native analyzer and the reference in dist/ print the same bytes on this platform,
# for runs the golden files cannot cover: standard error, error exits, and Windows paths.
reference-parity:
    cargo build --quiet --release -p esa-cli
    ./parity/reference-parity.sh

# Check the command line built as WebAssembly (npm/esa.wasm, run by npm/cli.js) against every
# golden file and against the reference. Needs `rustup target add wasm32-wasip1`.
wasi-parity:
    ./npm/build-wasm.sh
    @if [ ! -d dist ]; then npm run compile; fi
    ENERGY_STATE_ANALYZER_ENGINE=wasm cargo run --quiet --release -p esa-parity -- check -- "{{justfile_directory()}}/npm/cli.js"
    ENERGY_STATE_ANALYZER_ENGINE=wasm ./parity/reference-parity.sh "{{justfile_directory()}}/npm/cli.js"

# Build the analysis core as WebAssembly modules, one per language, into target/wasm-modules/.
# Needs `rustup target add wasm32-unknown-unknown` and a clang that can emit WebAssembly.
wasm:
    ./crates/esa-wasm/build-modules.sh

# Check that the WebAssembly modules report what the native analyzer reports for every fixture.
wasm-parity: wasm
    cargo build --quiet --release -p esa-cli
    node crates/esa-wasm/check-modules.mjs

# Check that the native grammars in crates/esa-grammars parse every source file, and broken variants
# of every fixture, into the same trees as the bundled WebAssembly grammars.
tree-parity:
    ./crates/esa-grammars/tree-parity.sh

# Format, lint, and unit-test the Rust workspace
rust-check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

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
