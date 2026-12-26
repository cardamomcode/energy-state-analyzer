// Check that the WebAssembly modules report what the native analyzer reports.
//
// Analyzes every file under the fixture corpus with the module for its language and compares
// each file's report with the native analyzer's, for three sets of options. The native analyzer
// is itself checked against the golden files (`just parity`), so agreement here means
// the modules match them too.
//
// Run from the repository root after `crates/esa-wasm/build-modules.sh` and
// `cargo build --release -p esa-cli`. Exits 0 when every report is identical, 1 otherwise.
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const MODULES = resolve("target/wasm-modules");
const NATIVE = resolve("target/release/esa");
const CORPUS = resolve("src/test/fixtures");
const CONFIG_FILE = join(MODULES, "check.esaconfig.json");
const DIFFERENCES_SHOWN = 10;

const strict = (mediumThreshold, highThreshold) => ({ mediumThreshold, highThreshold });
// `disabled` and `enabled` name editor settings for the modules; `disable` and `enable` name the
// same rules for the CLI.
const RUNS = [
  { name: "defaults", config: {}, includeTestFiles: false },
  { name: "test files included", config: {}, includeTestFiles: true },
  {
    name: "an opt-in check switched on",
    config: {},
    includeTestFiles: false,
    enabled: ["impedanceMismatch"],
    enable: "impedance-mismatch",
  },
  {
    name: "checks switched off",
    config: {},
    includeTestFiles: false,
    disabled: ["nesting", "coherence", "cyclomaticComplexity", "oversizedBlock"],
    disable: "nesting,coherence,complexity,oversized-block",
  },
  {
    name: "strict thresholds",
    config: {
      nesting: strict(0, 1),
      cyclomaticComplexity: strict(1, 3),
      cognitiveComplexity: strict(0, 4),
      parameterCount: strict(0, 2),
    },
    includeTestFiles: true,
  },
];

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** One loaded module, with text moved in and out of its memory as crates/esa-wasm/src/abi.rs describes. */
function load(file) {
  const wasm = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(file)), {}).exports;
  const withText = (text, use) => {
    const bytes = encoder.encode(text);
    const address = wasm.esa_alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, address, bytes.length).set(bytes);
    try {
      return use(address, bytes.length);
    } finally {
      wasm.esa_free(address, bytes.length);
    }
  };
  return {
    handles: (fileName) => withText(fileName, wasm.esa_handles) === 1,
    analyze: (request) =>
      withText(JSON.stringify(request), (requestAddress, requestLength) => {
        const packed = wasm.esa_analyze(requestAddress, requestLength);
        const address = Number(packed >> 32n);
        const length = Number(packed & 0xffffffffn);
        const response = decoder.decode(new Uint8Array(wasm.memory.buffer, address, length));
        wasm.esa_free(address, length);
        return JSON.parse(response);
      }),
  };
}

function filesBeneath(directory) {
  return readdirSync(directory)
    .sort()
    .flatMap((name) => {
      const path = join(directory, name);
      return statSync(path).isDirectory() ? filesBeneath(path) : [path];
    });
}

/** The native analyzer's report of the corpus: its reports by file path, and how many files it scanned. */
function nativeReport(run) {
  writeFileSync(CONFIG_FILE, JSON.stringify(run.config));
  const flags = [
    ".",
    "--config",
    CONFIG_FILE,
    "--fail-on",
    "high",
    ...(run.includeTestFiles ? ["--include-test-files"] : []),
    ...(run.disable ? ["--disable", run.disable] : []),
    ...(run.enable ? ["--enable", run.enable] : []),
  ];
  let output;
  try {
    output = execFileSync(NATIVE, flags, {
      cwd: CORPUS,
      encoding: "utf8",
      maxBuffer: 1 << 30,
    });
  } catch (failure) {
    // Exit code 1 means findings, which the fixtures are full of; the report is still printed.
    if (failure.status !== 1) throw failure;
    output = failure.stdout;
  }
  const report = JSON.parse(output);
  return { byPath: new Map(report.files.map((file) => [file.filePath, file])), filesScanned: report.filesScanned };
}

/** What the modules report for one run: a report per file with findings, and how many files they analyzed. */
function moduleReport(run, modules, files) {
  const byPath = new Map();
  let filesScanned = 0;
  for (const path of files) {
    const module = modules.find((candidate) => candidate.handles(path));
    if (!module) continue;
    filesScanned += 1;
    // Like the native analyzer, a module knows a file by its path from the working directory.
    const filePath = relative(CORPUS, path);
    const response = module.analyze({
      fileName: filePath,
      source: readFileSync(path, "utf8"),
      config: run.config,
      includeTestFiles: run.includeTestFiles,
      disabled: run.disabled ?? [],
      enabled: run.enabled ?? [],
    });
    if (response.error) throw new Error(`${path}: ${response.error}`);
    const [file] = response.report.files;
    if (file) byPath.set(filePath, { ...file, filePath });
  }
  return { byPath, filesScanned };
}

mkdirSync(MODULES, { recursive: true });
const moduleFiles = readdirSync(MODULES).filter((name) => name.endsWith(".wasm"));
if (moduleFiles.length === 0) {
  console.error(`wasm parity: no modules in ${MODULES}; run crates/esa-wasm/build-modules.sh`);
  process.exit(1);
}
const modules = moduleFiles.map((name) => load(join(MODULES, name)));
const files = filesBeneath(CORPUS);

let differing = 0;
for (const run of RUNS) {
  const native = nativeReport(run);
  const fromModules = moduleReport(run, modules, files);
  const paths = new Set([...native.byPath.keys(), ...fromModules.byPath.keys()]);
  const different = [...paths].filter(
    (path) => JSON.stringify(native.byPath.get(path)) !== JSON.stringify(fromModules.byPath.get(path)),
  );
  if (native.filesScanned !== fromModules.filesScanned) {
    different.push(`(files analyzed: native ${native.filesScanned}, modules ${fromModules.filesScanned})`);
  }
  if (different.length === 0) {
    console.log(`wasm parity: ${run.name}: ${fromModules.filesScanned} files, ${paths.size} reports are identical`);
  } else {
    differing += 1;
    console.error(`wasm parity: ${run.name}: ${different.length} differences`);
    for (const path of different.slice(0, DIFFERENCES_SHOWN)) console.error(`  ${path}`);
  }
}
process.exit(differing === 0 ? 0 : 1);
