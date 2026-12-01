// # Paths
//
// Erased path and encoding wrappers make filesystem call sites distinguish location from text and
// encoding. They preserve the underlying JavaScript string representation and do not validate existence,
// normalize paths, or read files. FsPath.fs owns those operations.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Paths

open Fable.Core

/// A file or directory path for the host filesystem's `node:fs`/`node:path` API.
///
/// `Path` is erased to its backing string in generated JavaScript, so binding calls receive a plain
/// string while callers cannot transpose a path with another string parameter.
///
/// decision: uses an erased single-case union (the Core.TreeSitter.NodeType pattern) so the F#
/// type checker catches transposed path/encoding arguments without changing the JavaScript API.
/// invariant: a `Path` is its backing string at run time — the FsPath bindings pass it to `node:fs` and
/// `node:path` unconverted, and type the strings `join` and `dirname` return as `Path` without
/// constructing one.
[<Erase>]
type Path = Path of string

/// A text encoding name for file reads (e.g. `utf8`).
///
/// decision: typed rather than left as a raw string so a read encoding cannot be confused
/// with the path it reads.
/// invariant: an `Encoding` is its backing string at run time — `FsPath.readFileSync` passes it to
/// `node:fs` unconverted.
[<Erase>]
type Encoding = Encoding of string
