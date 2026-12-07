// # ConfigSchema
//
// A project's `.esaconfig.json` is policy: a threshold that is silently not applied is worse than a load
// failure, because the scan still runs and still reports. This module checks parsed JSON against the set
// of keys and value types that Config.fs reads, and describes every mismatch by its dotted path, so a
// misspelled section or a quoted number stops the run instead of reverting to a default.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.ConfigSchema

open Fable.Core

/// The JSON value shapes a configuration key may hold.
type private ValueKind =
    | Integer
    | Number
    | Boolean
    | Text
    | NumberList
    | TextList

/// One schema position: a leaf of a given kind, or a nested object with its own allowed keys.
type private Entry =
    | Value of ValueKind
    | Section of (string * Entry) list

[<Emit("$0 !== null && typeof $0 === 'object' && !Array.isArray($0)")>]
let private isObject (value: obj) : bool = nativeOnly

[<Emit("Object.keys($0)")>]
let private keysOf (value: obj) : string array = nativeOnly

[<Emit("$0[$1]")>]
let private property (value: obj) (key: string) : obj = nativeOnly

[<Emit("$0 == null")>]
let private isAbsent (value: obj) : bool = nativeOnly

[<Emit("typeof $0 === 'number' && Number.isFinite($0)")>]
let private isNumber (value: obj) : bool = nativeOnly

[<Emit("Number.isInteger($0)")>]
let private isInteger (value: obj) : bool = nativeOnly

[<Emit("typeof $0 === 'boolean'")>]
let private isBoolean (value: obj) : bool = nativeOnly

[<Emit("typeof $0 === 'string'")>]
let private isText (value: obj) : bool = nativeOnly

[<Emit("Array.isArray($0) && $0.every($1)")>]
let private isListOf (value: obj) (isElement: obj -> bool) : bool = nativeOnly

let private thresholdPair =
    Section [ "mediumThreshold", Value Integer; "highThreshold", Value Integer ]

let private errorShadowingMode =
    Section
        [
            "threshold", Value Number
            "highThreshold", Value Number
            "minItems", Value Integer
        ]

/// Every key Config.parseFileConfig reads, with the value shape it expects.
///
/// invariant: a key read by Config.parseFileConfig must be listed here, or a project that sets it is
/// rejected. ConfigTests pins this by loading a file that sets every documented key.
let private rootSchema =
    Section
        [
            // Editors use this key to attach a JSON Schema; the analyzer does not read it.
            "$schema", Value Text
            // The file this one builds on. Config.readConfigDocument reads it; the analyzer does not.
            "extends", Value Text
            "nesting", thresholdPair
            "cyclomaticComplexity", thresholdPair
            "cognitiveComplexity", thresholdPair
            "parameterCount", thresholdPair
            "coherence",
            Section
                [
                    "largeFunctionLines", Value Integer
                    "maxLargeFunctions", Value Integer
                    "singleDomainNameShare", Value Number
                    "maxTypeDiversityRatio", Value Number
                    "minTypedCoverage", Value Number
                    "siblingOpenThreshold", Value Integer
                    "importBreadthThreshold", Value Integer
                    "highImportBreadthThreshold", Value Integer
                    "countTypeOnlyImports", Value Boolean
                    "memberImportFanOutThreshold", Value Integer
                    "utilsFileFunctionCount", Value Integer
                    "genericFunctionCount", Value Integer
                    "highFunctionCount", Value Integer
                    "godClassMethodCountMedium", Value Integer
                    "godClassMethodCountHigh", Value Integer
                    "largeFunctionSeverityMultiplier", Value Number
                ]
            "matchOpportunity", Section [ "minBranches", Value Integer ]
            "oversizedBranch",
            Section
                [
                    "lowThreshold", Value Integer
                    "mediumThreshold", Value Integer
                    "highThreshold", Value Integer
                ]
            "errorShadowing",
            Section
                [
                    "protectedScope", errorShadowingMode
                    "recovery", errorShadowingMode
                    "recoveryBlock", Section [ "maxLines", Value Integer ]
                ]
            "magicNumber", Section [ "allowlist", Value NumberList ]
            "magicString", Section [ "minDuplicates", Value Integer; "allowlist", Value TextList ]
        ]

/// Name a value shape the way a user would write it in JSON.
let private kindName kind =
    match kind with
    | Integer -> "an integer"
    | Number -> "a number"
    | Boolean -> "true or false"
    | Text -> "a string"
    | NumberList -> "an array of numbers"
    | TextList -> "an array of strings"

/// Check one leaf value against its declared shape.
let private matchesKind kind (value: obj) =
    match kind with
    | Integer -> isNumber value && isInteger value
    | Number -> isNumber value
    | Boolean -> isBoolean value
    | Text -> isText value
    | NumberList -> isListOf value isNumber
    | TextList -> isListOf value isText

/// Collect every mismatch below one schema position, in the order the keys appear in the file.
///
/// decision: a null value is skipped, not rejected, because Config.parseFileConfig already treats null
/// as "key not set" and the two must agree on what a file means.
let rec private problemsAt (path: string) (entry: Entry) (value: obj) : string list =
    match entry with
    | Value kind when matchesKind kind value -> []
    | Value kind -> [ "\"" + path + "\" must be " + kindName kind ]
    | Section _ when not (isObject value) -> [ "\"" + path + "\" must be an object" ]
    | Section entries ->
        let known = Map.ofList entries

        keysOf value
        |> Array.toList
        |> List.collect (fun key ->
            let keyPath = if path = "" then key else path + "." + key

            match Map.tryFind key known, property value key with
            | None, _ ->
                let allowed = entries |> List.map fst |> String.concat ", "
                [ "unknown key \"" + keyPath + "\" (expected one of: " + allowed + ")" ]
            | Some _, child when isAbsent child -> []
            | Some childEntry, child -> problemsAt keyPath childEntry child)

/// List every unknown key and wrongly typed value in a parsed project configuration; empty when the file
/// only sets keys the analyzer reads, with values of the expected shape.
let configProblems (raw: obj) : string list =
    if isObject raw then
        problemsAt "" rootSchema raw
    else
        [ "the top level must be a JSON object" ]
