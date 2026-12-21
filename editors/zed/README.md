# Energy State Analyzer for Zed

Shows the findings of [Energy State Analyzer](../../README.md) in Zed as diagnostics, as you type: excessive nesting, cyclomatic and cognitive complexity, magic values, parameter explosion, and [the other rules](../../README.md#what-it-detects). It covers Python, Rust, TypeScript and TSX, C++, C#, Kotlin, F#, and Erlang.

The extension starts the analyzer's language server, `energy-state-analyzer --lsp`, and holds no analysis of its own. What the server reports, and what it leaves to the command line, is described in [Findings in an editor](../../docs/cli.md#findings-in-an-editor---lsp).

## Which analyzer runs

The first of these that is found:

1. The command your Zed settings name (below).
2. `energy-state-analyzer` or `esa` on your search path, for instance after `npm install --global energy-state-analyzer`. A project that pins a version of the analyzer then gets that version's findings in the editor. A command from before 2.5.0 is passed over.
3. The native binary of the latest [release](https://github.com/cardamomcode/energy-state-analyzer/releases), which the extension downloads and keeps up to date. There are binaries for Linux (glibc 2.28 or later), macOS, and Windows, on x86-64 and ARM64. When the latest release has no binary for your platform, the newest one that has is used, and when GitHub cannot be reached, the binary downloaded before.

The analyzer must be version 2.5.0 or later; earlier versions have no `--lsp`. The extension checks this by running the command it found with `--version`, the one thing it asks Zed's leave to run. The command your settings name is not checked.

On Linux without glibc, such as Alpine or NixOS, the downloaded binary cannot start, and the extension says so instead of starting it. Install the analyzer with npm there (`npm install --global energy-state-analyzer`), which runs its WebAssembly build.

## Settings

Thresholds and rules come from the project's [`.esaconfig.json`](../../docs/configuration.md) and `.esaignore`, the same files the command line reads. A change to either is picked up without restarting the server.

To run a particular command, name it in Zed's `settings.json`:

```json
{
  "lsp": {
    "energy-state-analyzer": {
      "binary": {
        "path": "/path/to/esa",
        "arguments": ["--lsp"]
      }
    }
  }
}
```

To switch the analyzer off for one language, leave it out of that language's servers:

```json
{
  "languages": {
    "Python": {
      "language_servers": ["!energy-state-analyzer", "..."]
    }
  }
}
```

C#, Kotlin, F#, and Erlang are languages Zed gets from extensions; install the extension for the language as well.

## Development

Install the folder as a dev extension with `zed: install dev extension`; Zed builds it for `wasm32-wasip2`. `just zed-check` formats, lints, tests, and builds it. The crate is not a member of the repository's Cargo workspace, and its version in `extension.toml` is its own, not the analyzer's.
