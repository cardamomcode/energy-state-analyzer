// Runs the command line built as a WebAssembly (WASI) module, npm/esa.wasm. It is the same
// program as the native analyzer and prints the same reports; npm/cli.js uses it where no native
// package fits the machine.
//
// WASI gives a module files and standard streams, but no working directory and no way to start
// a process. The module therefore gets the working directory in PWD and asks for `git` through
// two imported functions (crates/esa-cli/src/host.rs).
//
// decision: the module sees the whole file system from its root, because the command line takes
// absolute paths, paths that lead upwards, and looks for configuration in parent directories.
// It is the user's own analyzer, not untrusted code.
// invariant: Windows is not served: its paths have no single root to open. Every Windows machine
// npm supports has a native package.
'use strict';

const { spawnSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

const MODULE_PATH = join(__dirname, 'esa.wasm');
const REQUEST_SEPARATOR = '\0';
/** The response header: started, succeeded, and the length of standard output (four bytes). */
const HEADER_LENGTH = 6;
const STDOUT_LENGTH_OFFSET = 2;
/** More than any report or file `git` is asked for; the module applies its own, smaller limit. */
const LARGEST_GIT_OUTPUT = 1 << 30;

/** Node announces that WASI is experimental on first use; that is not the user's concern. */
function withoutWasiWarning(load) {
  const emit = process.emitWarning;
  process.emitWarning = (warning, ...rest) => {
    if (!String(warning).includes('WASI')) emit.call(process, warning, ...rest);
  };
  try {
    return load();
  } finally {
    process.emitWarning = emit;
  }
}

/** Run one `git` request and frame what it gave as the module expects. */
function gitResponse(request) {
  const [directory, ...gitArguments] = request.split(REQUEST_SEPARATOR);
  const result = spawnSync('git', gitArguments, {
    cwd: directory,
    stdio: ['ignore', 'pipe', 'pipe'],
    maxBuffer: LARGEST_GIT_OUTPUT,
  });
  const started = !result.error;
  const stdout = started ? result.stdout : Buffer.alloc(0);
  const stderr = started ? result.stderr : Buffer.alloc(0);
  const header = Buffer.alloc(HEADER_LENGTH);
  header[0] = started ? 1 : 0;
  header[1] = started && result.status === 0 ? 1 : 0;
  header.writeUInt32LE(stdout.length, STDOUT_LENGTH_OFFSET);
  return Buffer.concat([header, stdout, stderr]);
}

/** The functions the module imports for `git`. The response waits here between the two calls. */
function gitImports(memory) {
  let response = Buffer.alloc(0);
  return {
    git_run(address, length) {
      const request = Buffer.from(memory().buffer, address, length).toString('utf8');
      response = gitResponse(request);
      return response.length;
    },
    git_take(address) {
      new Uint8Array(memory().buffer, address, response.length).set(response);
    },
  };
}

/** Run the module with the given arguments and this process's streams; return its exit code. */
function runWasm(commandArguments) {
  if (process.platform === 'win32') {
    throw new Error('the WebAssembly analyzer does not run on Windows');
  }
  const { WASI } = withoutWasiWarning(() => require('node:wasi'));
  const wasi = new WASI({
    version: 'preview1',
    args: ['esa', ...commandArguments],
    env: { ...process.env, PWD: process.cwd() },
    preopens: { '/': '/' },
    returnOnExit: true,
  });
  const module = new WebAssembly.Module(readFileSync(MODULE_PATH));
  let instance;
  instance = new WebAssembly.Instance(module, {
    ...wasi.getImportObject(),
    esa_host: gitImports(() => instance.exports.memory),
  });
  return wasi.start(instance);
}

module.exports = { runWasm, MODULE_PATH };
