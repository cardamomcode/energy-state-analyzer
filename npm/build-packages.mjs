#!/usr/bin/env node
// Builds the npm packages that carry the native analyzer, one per platform, from the release
// archives (crates/esa-cli/pack-binary.sh), and names them as optional dependencies of the main
// package.
//
//   node npm/build-packages.mjs <archives directory> <output directory>
//   node npm/build-packages.mjs --add-dependencies
//
// The first form unpacks every esa-<rust target> archive found and writes
// <output directory>/energy-state-analyzer-<os>-<cpu>/ ready for `npm publish`. A platform whose
// archive is absent is skipped and named on standard error.
//
// The second form writes all six packages into package.json as optionalDependencies at the main
// package's own version. It is run on the release runner just before `npm publish` and its
// result is never committed.
//
// decision: the optional dependencies are not in the committed package.json, because `npm ci`
// in this repository would then need the platform packages of a version not yet released.
// invariant: a platform package has the version of the main package it is released with, and the
// main package depends on exactly that version.
import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const manifestPath = join(root, 'package.json');
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const platforms = JSON.parse(readFileSync(join(root, 'npm', 'platforms.json'), 'utf8'));
const EXECUTABLE = 0o755;

const packageName = platform => `${manifest.name}-${platform.os}-${platform.cpu}`;
const isWindows = platform => platform.os === 'win32';

function addDependencies() {
  manifest.optionalDependencies = Object.fromEntries(
    platforms.map(platform => [packageName(platform), manifest.version])
  );
  writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');
}

/** Unpack one archive into `scratch` and return the folder it holds. */
function unpack(archive, scratch, platform) {
  mkdirSync(scratch, { recursive: true });
  if (isWindows(platform)) {
    execFileSync('unzip', ['-q', archive, '-d', scratch]);
  } else {
    execFileSync('tar', ['-xzf', archive, '-C', scratch]);
  }
  return join(scratch, `esa-${platform.target}`);
}

function platformManifest(platform) {
  return {
    name: packageName(platform),
    version: manifest.version,
    description: `The native Energy State Analyzer for ${platform.os} ${platform.cpu}. Install ${manifest.name} instead; it selects this package.`,
    license: manifest.license,
    repository: { ...manifest.repository, url: `git+${manifest.repository.url}` },
    os: [platform.os],
    cpu: [platform.cpu],
    ...(platform.libc ? { libc: [platform.libc] } : {}),
  };
}

/**
 * The README of a platform package: what the package is, then the main package's README.
 *
 * decision: the main README is repeated here, because a reader who lands on a platform package
 * on npm should find what the analyzer is without following a link, and because package scores
 * such as Socket's quality score count a README of a few lines against the package.
 * The main README's links into the repository are relative; npm resolves them against the
 * `repository` of the platform manifest, which is the main package's.
 */
function platformReadme(platform) {
  const name = packageName(platform);
  const mainReadme = readFileSync(join(root, 'README.md'), 'utf8').replace(/^# .*\n+/, '');
  return (
    `# ${name}\n\n` +
    `The native analyzer of [${manifest.name}](https://www.npmjs.com/package/${manifest.name}) for ${platform.os} ${platform.cpu}. ` +
    `Install \`${manifest.name}\`; npm adds this package when it fits the machine. ` +
    `The rest of this page is the README of \`${manifest.name}\`.\n\n` +
    mainReadme
  );
}

function buildPackage(platform, archives, output) {
  const archive = join(archives, `esa-${platform.target}.${isWindows(platform) ? 'zip' : 'tar.gz'}`);
  if (!existsSync(archive)) {
    console.error(`build-packages: no archive for ${platform.target}; skipped`);
    return;
  }
  const scratch = join(output, '.unpacked', platform.target);
  const unpacked = unpack(archive, scratch, platform);
  const folder = join(output, packageName(platform));
  const binary = isWindows(platform) ? 'esa.exe' : 'esa';
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  copyFileSync(join(unpacked, binary), join(folder, binary));
  chmodSync(join(folder, binary), EXECUTABLE);
  copyFileSync(join(unpacked, 'LICENSE'), join(folder, 'LICENSE'));
  cpSync(join(unpacked, 'licenses'), join(folder, 'licenses'), { recursive: true });
  writeFileSync(join(folder, 'package.json'), JSON.stringify(platformManifest(platform), null, 2) + '\n');
  writeFileSync(join(folder, 'README.md'), platformReadme(platform));
  console.log(folder);
}

function buildPackages(archives, output) {
  platforms.forEach(platform => buildPackage(platform, archives, output));
  rmSync(join(output, '.unpacked'), { recursive: true, force: true });
}

const [first, second] = process.argv.slice(2);
if (first === '--add-dependencies' && second === undefined) {
  addDependencies();
} else if (first && second) {
  buildPackages(first, second);
} else {
  console.error('usage: build-packages.mjs <archives directory> <output directory> | --add-dependencies');
  process.exit(2);
}
