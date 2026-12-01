// # CliNode
//
// These narrow Node bindings supply process arguments, command execution, console output, and exit
// behavior to the CLI. Calls retain native exception behavior unless a safe Core/NodeInterop wrapper is
// used. Bundle-relative asset lookup uses the emitted script location rather than the invoking working
// directory.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.CliNode

open Fable.Core
open Fable.Core.JS

// Narrow Node interop surface shared by CLI mode modules.
//
// decision: filesystem and path bindings come from Core.FsPath; this module owns only CLI process
// and output bindings so Node interop remains centralized without coupling Core to CLI behavior.

open Energy.Core.Paths

/// Execute a command synchronously with the supplied argument array and Node options; process failures
/// throw to the caller.
[<Import("execFileSync", "node:child_process")>]
let execFileSync (command: string) (arguments: string array) (options: obj) : string = nativeOnly

/// Test whether a Node stat result describes a regular file before accepting a CLI input.
[<Emit("$0.isFile()")>]
let isFile (stat: obj) : bool = nativeOnly

/// Read process arguments after the Node executable and CLI entry script.
[<Emit("process.argv.slice(2)")>]
let argv () : string array = nativeOnly

/// Directory containing the emitted CLI bundle, used to resolve packaged grammar assets.
[<Emit("__dirname")>]
let bundleDirectory: Path = nativeOnly

/// Terminate the Node process with the requested exit code; pending work is not awaited.
[<Emit("process.exit($0)")>]
let exit (code: int) : unit = nativeOnly

/// Write one diagnostic message to stderr through the Node console.
let error (message: string) : unit = console.error (message)

/// Write bytes to a file descriptor, returning how many were accepted. A full non-blocking pipe throws
/// an error whose `code` is `EAGAIN`.
[<Import("writeSync", "node:fs")>]
let private writeSync (descriptor: int) (data: obj) (offset: int) : int = nativeOnly

/// Encode text as the UTF-8 bytes written to stdout.
[<Emit("Buffer.from($0, 'utf8')")>]
let private utf8Bytes (text: string) : obj = nativeOnly

/// Read the length of an encoded buffer.
[<Emit("$0.length")>]
let private byteLength (data: obj) : int = nativeOnly

/// Read the Node error code of a caught exception, or an empty string when it has none.
[<Emit("($0 && $0.code) || ''")>]
let private errorCode (error: exn) : string = nativeOnly

/// Block the thread briefly while a reader drains a full pipe.
[<Emit("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, $0)")>]
let private pause (milliseconds: int) : unit = nativeOnly

/// File descriptor of the process's standard output.
let private stdoutDescriptor = 1

/// How long to wait before offering more bytes to a full pipe.
let private fullPipePauseMilliseconds = 2

/// Write one report string to stdout and return only when all of it has been handed to the reader.
///
/// decision: the report is written synchronously. The CLI ends with `process.exit`, which does not wait
/// for buffered output, so a report written through the console to a pipe would be cut off at the
/// pipe's 64 KB capacity whenever the reader is slower than the analyzer. A reader that has gone away
/// (`| head`) ends the write quietly.
let output (message: string) : unit =
    let data = utf8Bytes (message + "\n")

    /// Offer the remaining bytes until the pipe has accepted them all.
    let rec writeFrom (offset: int) =
        if offset < byteLength data then
            let written =
                try
                    Some(writeSync stdoutDescriptor data offset)
                with error ->
                    match errorCode error with
                    | "EAGAIN" ->
                        pause fullPipePauseMilliseconds
                        Some 0
                    | "EPIPE" -> None
                    | _ -> raise error

            written |> Option.iter (fun count -> writeFrom (offset + count))

    writeFrom 0

/// Serialize a report as indented JSON for the command's stdout contract.
[<Emit("JSON.stringify($0, null, 2)")>]
let stringify (value: obj) : string = nativeOnly
