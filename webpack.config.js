/**
 * Package Fable's extension and CLI entries for Node consumers.
 *
 * Each entry uses its own generated module tree so concurrent watchers cannot mix runtime copies.
 * The extension keeps vscode external; it analyzes through the modules in modules/ and bundles no
 * parser. The CLI bundles the parser runtime, copies its WASM, and receives the executable shebang
 * required by npm bin entry points. Each configuration bails on build errors.
 * See docs/source-guide.md and docs/architecture.md for the authored-source reading path.
 */
'use strict';

const path = require('path');
const webpack = require('webpack');
const CopyPlugin = require('copy-webpack-plugin');

/** @typedef {import('webpack').Configuration} WebpackConfig */

// Fable emits ESM into fable-out. Webpack consumes those plain JS modules and produces the
// CommonJS filenames that package.json exposes to VS Code and npm.
// decision: the extension and CLI have separate Fable output roots because their watchers copy
// runtime modules non-atomically; webpack must never resolve an entry from a partial shared tree.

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
  experiments: {
    asyncWebAssembly: true
  },
  resolve: {
    extensions: ['.js']
  },
  bail: true,
  module: {
    rules: [
      {
        test: /\.wasm$/,
        type: 'asset/resource',
        generator: {
          filename: '[name][ext]'
        }
      }
    ]
  },
  devtool: 'nosources-source-map',
  infrastructureLogging: {
    level: 'log'
  }
};

/** Bundle the CLI entry as the executable CommonJS npm command.
 * @type WebpackConfig */
const cliConfig = {
  target: 'node',
  mode: 'none',
  entry: './fable-out/cli/Main.js',
  output: {
    path: path.resolve(__dirname, 'dist'),
    filename: 'cli.js',
    libraryTarget: 'commonjs2'
  },
  experiments: {
    asyncWebAssembly: true
  },
  resolve: {
    extensions: ['.js']
  },
  bail: true,
  plugins: [
    // The CLI loads the parser runtime's WASM from beside its bundle.
    new CopyPlugin({
      patterns: [
        {
          from: path.resolve(__dirname, 'node_modules/web-tree-sitter/web-tree-sitter.wasm'),
          to: path.resolve(__dirname, 'dist/web-tree-sitter.wasm')
        }
      ]
    }),
    // decision: restore the CLI shebang because webpack strips it and npm bin entries execute directly.
    new webpack.BannerPlugin({ banner: '#!/usr/bin/env node', raw: true, entryOnly: true })
  ],
  devtool: 'nosources-source-map'
};

module.exports = [extensionConfig, cliConfig];
