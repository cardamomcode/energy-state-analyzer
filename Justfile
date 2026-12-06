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
# SARIF report per project under fsharp-analyzer-reports/ for CI code-scanning. With no args, it
# checks src/. Examples: `just fsharp-analyze`, `just fsharp-analyze src/EnergyState.fsproj cli/
# EnergyState.Cli.fsproj`.
fsharp-analyze *args:
    @paths="{{args}}"; [ -z "$paths" ] && paths=src/EnergyState.fsproj; \
    for p in $paths; do \
      echo ">> restoring $p"; dotnet restore "$p"; \
      mkdir -p fsharp-analyzer-reports; \
      echo ">> analyzing $p"; dotnet msbuild /t:AnalyzeFSharpProject "$p" || true; \
    done

# Trigger the CI workflow against a branch (main by default) to scan the default branch and upload
# SARIF to GitHub Code Scanning. PR uploads only populate the PR-level view, so this is how you push
# a scan of main itself. Use after the ci.yml schedule/dispatch change merges. Examples:
# `just fsharp-scan-main`, `just fsharp-scan-main refs/heads/main`.
fsharp-scan-main *args:
    @ref="{{args}}"; [ -z "$ref" ] && ref=main; \
    echo ">> triggering CI on $ref"; \
    gh workflow trigger ci.yml --ref "$ref" || { echo "gh workflow trigger failed (is gh authenticated with write access?)" >&2; exit 1; };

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

# Check the native analyzer (crates/esa-cli) against the golden files, for the part of the reference
# it implements so far: every rule, suppressions, syntax errors, and the JSON report, for Python.
# Widen the directory here, and the CI step, as languages are ported.
native-parity:
    cargo build --quiet --release -p esa-cli
    cargo run --quiet --release -p esa-parity -- check --case fixtures --only python -- "{{justfile_directory()}}/target/release/esa"
    cargo run --quiet --release -p esa-parity -- check --case fixtures-include-test-files --only python -- "{{justfile_directory()}}/target/release/esa"
    cargo run --quiet --release -p esa-parity -- check --case fixtures-strict --only python -- "{{justfile_directory()}}/target/release/esa"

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
