// The WebAssembly half of the tree parity check (see tree-parity.sh).
//
// Reads `<wasm file>\t<path>` lines from standard input, parses each file with web-tree-sitter and
// the bundled grammar, and writes `<out-dir>/<path>.tree`.
//
// invariant: the outline format is the one `outline` in src/outline.rs writes; change both together.
// Run from the repository root, which is where `grammars/` and the listed paths are resolved.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { Language, Parser } from 'web-tree-sitter';

const flagLetters = [['isNamed', 'n'], ['isMissing', 'M'], ['isError', 'E'], ['isExtra', 'X']];

function outline(tree) {
  const cursor = tree.walk();
  const lines = [];
  let depth = 0;
  for (;;) {
    const node = cursor.currentNode;
    const flags = flagLetters.filter(([property]) => node[property]).map(([, letter]) => letter).join('');
    const { startPosition: start, endPosition: end } = node;
    const field = cursor.currentFieldName ?? '';
    lines.push(
      `${' '.repeat(depth)}${field}:${node.type} [${flags}] ${start.row}:${start.column}-${end.row}:${end.column}`,
    );
    if (cursor.gotoFirstChild()) {
      depth += 1;
      continue;
    }
    while (!cursor.gotoNextSibling()) {
      if (!cursor.gotoParent()) return lines.join('\n') + '\n';
      depth -= 1;
    }
  }
}

const [outDirectory] = process.argv.slice(2);
if (!outDirectory) {
  console.error('Usage: node dump-wasm.mjs <out-dir> < file-list');
  process.exit(2);
}

await Parser.init();
const languages = new Map();
const listed = readFileSync(0, 'utf8').split('\n').filter(Boolean).map((line) => line.split('\t'));
for (const [wasmFile, path] of listed) {
  if (!languages.has(wasmFile)) languages.set(wasmFile, await Language.load(join('grammars', wasmFile)));
  const parser = new Parser();
  parser.setLanguage(languages.get(wasmFile));
  const tree = parser.parse(readFileSync(path, 'utf8'));
  const target = join(outDirectory, `${path}.tree`);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, outline(tree));
  tree.delete();
  parser.delete();
}
console.log(`wasm: ${listed.length} trees`);
