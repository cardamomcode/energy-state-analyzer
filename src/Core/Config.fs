// # Config
//
// What the extension does with a project's `.esaconfig.json`: finds the file that governs a document, reads
// it laid over the files it extends, and checks it. The document itself goes to the analysis module, which
// owns the defaults and reads the values (crates/esa-core/src/config.rs). Missing automatic configuration
// is no error, while a selected file that cannot be read or is invalid is a typed one. The editor's default
// colors are declared here too.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Config

open Fable.Core
open Energy.Core.Paths
open Energy.Core.FsPath

/// A project configuration that cannot be used as the selected analysis policy.
type ConfigError =
    | ConfigNotFound of path: string
    | ConfigReadFailed of path: string * message: string
    | ConfigInvalid of path: string * message: string

/// Render a selected policy-file failure for the CLI or editor.
let configErrorMessage =
    function
    | ConfigNotFound path -> "Configuration file not found: " + path
    | ConfigReadFailed(path, message) -> "Could not read configuration " + path + ": " + message
    | ConfigInvalid(path, message) -> "Invalid configuration " + path + ": " + message

/// Default editor energy-level colors and background opacity.
///
/// decision: color defaults live here (not in the extension) so there is one definition of "default
/// amber"; the separate "colors stay a VS Code setting" decision only means colors are never *read*
/// from .esaconfig.json at runtime — this is where they are declared, not where hosts pull them from.
type EnergyColors =
    {
        HighEnergy: string
        MediumEnergy: string
        LowEnergy: string
        BackgroundOpacity: float
    }

/// Default severity colors and background opacity used when editor settings provide no override.
let defaultEnergyColors =
    {
        HighEnergy = "#fb8500"
        MediumEnergy = "#ffb703"
        LowEnergy = "#99dd99"
        BackgroundOpacity = 0.1
    }

/// The name of a project configuration file, looked up in a directory and its parents.
let configFileName = ".esaconfig.json"

/// Read one property of a JSON object by key, exposed as a tiny [<Emit>] bracket binding.
///
/// decision: property access stays as an [<Emit>] binding rather than casting through a Map, so
/// arbitrary nested JSON navigates without Fable turning plain objects into .NET Maps.
[<Emit("$0[$1]")>]
let private getProp (value: obj) (key: string) : obj = nativeOnly

/// Recognize null or missing JavaScript properties at the JSON configuration boundary.
[<Emit("$0 == null")>]
let private isNullOrUndefined (value: obj) : bool = nativeOnly

/// Read one property of a JSON object as an opaque value, None when the key is absent or null.
let private field (parent: obj) (key: string) : obj option =
    let value = getProp parent key

    if isNullOrUndefined value then None else Some value

/// Locate the nearest `.esaconfig.json` by walking up from the start directory.
///
/// decision: discovery follows the nearest-ancestor convention of `.gitignore` and linter configs, so
/// one file configures every subtree.
let findConfigFile (startDir: Path) : Path option =
    /// Search this directory then its parents, stopping at the first config file or the filesystem
    /// root.
    let rec walkUp (dir: Path) : Path option =
        let candidate = joinPath dir (Path configFileName)

        if existsSync candidate then
            Some candidate
        else
            let parent = dirname dir

            // dirname returns its input at the filesystem root (e.g. "/" or "C:\"), so equal means done.
            if isNullOrUndefined parent || parent = dir then
                None
            else
                walkUp parent

    walkUp startDir

/// The project a file belongs to: the nearest directory from the file's own directory up to the boundary
/// that holds a `.esaconfig.json`, or the boundary itself when none of them does.
///
/// decision: the editor passes the workspace folder as the boundary, so a package with its own
/// `.esaconfig.json` inside a monorepo is analyzed the way a scan run from that package analyzes it,
/// while a project without a nested file keeps resolving from the workspace folder as before.
/// invariant: `filePath` is the boundary or lies below it. For a file elsewhere the walk never meets the
/// boundary and would stop at an unrelated `.esaconfig.json` above the file.
let projectRootFor (boundary: Path) (filePath: Path) : Path =
    /// Stop at the boundary, at the first directory with a config file, or at the filesystem root.
    let rec walkUp (dir: Path) : Path =
        if dir = boundary || existsSync (joinPath dir (Path configFileName)) then
            dir
        else
            let parent = dirname dir

            if isNullOrUndefined parent || parent = dir then
                boundary
            else
                walkUp parent

    if filePath = boundary then
        boundary
    else
        walkUp (dirname filePath)

/// The directory a project's files are named from: the nearest one at or above `project` that holds a
/// `.esaconfig.json` or is the top of a git checkout, else `project` itself.
///
/// decision: the command line's `project_root`, so the test-file check answers the same when a folder
/// inside a project, such as `tests/`, is opened as the workspace.
/// invariant: only names come from this root; configuration and `.esaignore` stay with the project.
let namingRoot (project: Path) : Path =
    /// Search this directory then its parents, stopping at the filesystem root.
    let rec walkUp (dir: Path) : Path =
        if
            existsSync (joinPath dir (Path configFileName))
            || existsSync (joinPath dir (Path ".git"))
        then
            dir
        else
            let parent = dirname dir

            if isNullOrUndefined parent || parent = dir then
                project
            else
                walkUp parent

    walkUp project

/// Read and parse a selected `.esaconfig.json` file, preserving read and syntax failures.
///
/// decision: absence is handled only by upward discovery; once a file is selected, invalid content
/// must not silently replace the project's policy with defaults.
let readConfigJson (Path filePath as path) : Result<obj, ConfigError> =
    if not (existsSync path) then
        Error(ConfigNotFound filePath)
    else
        Energy.Core.NodeInterop.readFileSyncSafe path (Encoding "utf8")
        |> Result.mapError (fun message -> ConfigReadFailed(filePath, message))
        |> Result.bind (fun source ->
            Energy.Core.NodeInterop.jsonParseResult source
            |> Result.mapError (fun message -> ConfigInvalid(filePath, message)))

/// The key under which a configuration names the file it builds on.
let extendsKey = "extends"

/// The most files one configuration may build on through `extends`, one after the other. It bounds a
/// chain that never ends, such as one that runs through a directory link to itself.
let private longestExtendsChain = 16

/// Recognize a JSON object, as opposed to an array, a primitive, or null.
[<Emit("typeof $0 === 'object' && $0 !== null && !Array.isArray($0)")>]
let private isJsonObject (value: obj) : bool = nativeOnly

/// Recognize a JSON array.
[<Emit("Array.isArray($0)")>]
let private isJsonArray (value: obj) : bool = nativeOnly

/// List the keys a JSON object sets, in the order it sets them.
[<Emit("Object.keys($0)")>]
let private jsonKeys (value: obj) : string array = nativeOnly

/// Build a JSON object from keys and values.
[<Emit("Object.fromEntries($0)")>]
let private jsonObject (entries: (string * obj) array) : obj = nativeOnly

/// The document that results from laying `upper` over `lower`: a configuration over the one it extends.
///
/// invariant: sections are combined key by key. A list is the lower list followed by the upper entries
/// it lacks, so an extending file adds to an allowlist and cannot shorten it, as a project's allowlist
/// adds to the built-in one. Any other value in `upper` replaces the one in `lower`, and a null in
/// `upper` leaves the lower value in force. `layered` in `crates/esa-core/src/config.rs` is the same rule.
let rec layered (lower: obj) (upper: obj) : obj =
    if isNullOrUndefined upper then
        lower
    elif isJsonObject lower && isJsonObject upper then
        Array.append (jsonKeys lower) (jsonKeys upper)
        |> Array.distinct
        |> Array.map (fun key -> key, layered (getProp lower key) (getProp upper key))
        |> jsonObject
    elif isJsonArray lower && isJsonArray upper then
        Array.append (unbox<obj array> lower) (unbox<obj array> upper)
        |> Array.distinct
        |> box
    else
        upper

/// Name the extending file after a failure in a file it extends.
let private extendedBy (Path extending) (error: ConfigError) : ConfigError =
    let suffix = " (extended by " + extending + ")"

    match error with
    | ConfigNotFound path -> ConfigNotFound(path + suffix)
    | ConfigReadFailed(path, message) -> ConfigReadFailed(path, message + suffix)
    | ConfigInvalid(path, message) -> ConfigInvalid(path, message + suffix)

/// Read a selected `.esaconfig.json` laid over the files it extends.
///
/// invariant: `extends` is a path read from the directory of the file that holds it. The file it names
/// may extend another; each file is checked against the schema on its own, so a problem names the file
/// it is in, followed by the file that extends it.
/// invariant: a file that extends itself, directly or through others, is an error.
let readConfigDocument (path: Path) : Result<obj, ConfigError> =
    /// `chain` holds the resolved paths of the files being read, innermost first.
    let rec read (chain: Path list) (Path filePath as path) : Result<obj, ConfigError> =
        let resolved = resolvePath path

        if List.contains resolved chain then
            Error(ConfigInvalid(filePath, "\"extends\" leads back to this file"))
        elif List.length chain = longestExtendsChain then
            Error(ConfigInvalid(filePath, $"more than %i{longestExtendsChain} files extend one another"))
        else
            readConfigJson path
            |> Result.bind (fun own ->
                match Energy.Core.ConfigSchema.configProblems own with
                | [] -> Ok own
                | problems -> Error(ConfigInvalid(filePath, String.concat "; " problems)))
            |> Result.bind (fun own ->
                match field own extendsKey with
                | None -> Ok own
                | Some extended ->
                    resolveFrom (dirname resolved) (Path(unbox<string> extended))
                    |> read (resolved :: chain)
                    |> Result.mapError (extendedBy path)
                    |> Result.map (fun lower -> layered lower own))

    read [] path
