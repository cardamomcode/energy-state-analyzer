#!/usr/bin/env node
// The command the npm package installs. It runs the native analyzer when the package for this
// platform is installed, and otherwise the same analyzer built as WebAssembly (npm/wasm.js). The
// two are one program and print the same reports.
//
// npm installs at most one platform package beside this one: each is an optional dependency that
// declares the operating system and processor it is for (npm/build-packages.mjs).
//
// decision: a missing platform package is not an error. npm skips optional dependencies that do
// not fit the machine or cannot be fetched, and musl Linux has none, so the WebAssembly build is
// what runs there.
// decision: ENERGY_STATE_ANALYZER_ENGINE names the build to run, so a suspected difference
// between them can be checked on the spot: `native` (an error when its package is absent),
// `wasm`, or `javascript`, the earlier analyzer in dist/cli.js, kept until it is removed.
'use strict';

const { spawnSync } = require('node:child_process');

const ENGINE_VARIABLE = 'ENERGY_STATE_ANALYZER_ENGINE';
const SIGNAL_EXIT_BASE = 128;
const FAILURE = 2;

/** The path of this platform's native analyzer, or null when its package is not installed. */
function nativeBinary() {
  const name = `energy-state-analyzer-${process.platform}-${process.arch}`;
  const binary = process.platform === 'win32' ? 'esa.exe' : 'esa';
  try {
    return require.resolve(`${name}/${binary}`);
  } catch {
    return null;
  }
}

/** Run the native analyzer with this process's arguments and streams; return its exit code. */
function runNative(binary) {
  const result = spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
  if (result.error) {
    console.error(`energy-state-analyzer: cannot run ${binary}: ${result.error.message}`);
    return FAILURE;
  }
  if (result.signal) {
    const number = require('node:os').constants.signals[result.signal] ?? 0;
    return SIGNAL_EXIT_BASE + number;
  }
  return result.status ?? FAILURE;
}

function main() {
  const engine = process.env[ENGINE_VARIABLE] ?? '';
  if (!['', 'native', 'wasm', 'javascript'].includes(engine)) {
    console.error(
      `energy-state-analyzer: ${ENGINE_VARIABLE} must be "native", "wasm" or "javascript", not "${engine}"`
    );
    process.exitCode = FAILURE;
    return;
  }
  if (engine === 'javascript') {
    require('../dist/cli.js');
    return;
  }
  const binary = engine === 'wasm' ? null : nativeBinary();
  if (binary) {
    process.exitCode = runNative(binary);
    return;
  }
  if (engine === 'native') {
    console.error(
      `energy-state-analyzer: no native analyzer is installed for ${process.platform} ${process.arch}`
    );
    process.exitCode = FAILURE;
    return;
  }
  process.exitCode = runWebAssembly();
}

/** Run the WebAssembly build with this process's arguments; return its exit code. */
function runWebAssembly() {
  try {
    return require('./wasm.js').runWasm(process.argv.slice(2));
  } catch (error) {
    console.error(`energy-state-analyzer: cannot run the WebAssembly analyzer: ${error.message}`);
    return FAILURE;
  }
}

main();
