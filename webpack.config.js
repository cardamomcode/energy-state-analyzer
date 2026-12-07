/**
 * Package Fable's extension entry for the VS Code Node host.
 *
 * The extension keeps vscode external; it analyzes through the modules in modules/ and bundles no
 * parser and no analyzer. The configuration bails on build errors.
 * See docs/source-guide.md and docs/architecture.md for the authored-source reading path.
 */
'use strict';

const path = require('path');

/** @typedef {import('webpack').Configuration} WebpackConfig */

// Fable emits ESM into fable-out. Webpack consumes those plain JS modules and produces the
// CommonJS filename that package.json exposes to VS Code.

/** Bundle the extension entry for the VS Code Node host.
 * @type WebpackConfig */
const extensionConfig = {
  target: 'node',
  mode: 'none',
  entry: './fable-out/extension/Extension/Extension.js',
  output: {
    path: path.resolve(__dirname, 'dist'),
    filename: 'extension.js',
    libraryTarget: 'commonjs2'
  },
  externals: {
    vscode: 'commonjs vscode'
  },
  resolve: {
    extensions: ['.js']
  },
  bail: true,
  devtool: 'nosources-source-map',
  infrastructureLogging: {
    level: 'log'
  }
};

module.exports = extensionConfig;
