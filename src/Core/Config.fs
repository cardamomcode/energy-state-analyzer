// # Config
//
// Configuration gives the CLI and editor one set of detector defaults. Optional project-file values
// overlay those defaults after explicit-path or nearest-parent discovery; missing automatic configuration
// uses defaults, while selected-file read or parse failures remain typed errors. Hosts apply their own
// permitted overrides after this boundary. See ../Cli.fs and ../Extension/ConfigurationValues.fs for
// precedence.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Config

// Define every analyzer default and load a project's `.esaconfig.json` over those defaults.
//
// decision: this file is the single source of truth for every analyzer config value. Thresholds,
// allowlists, ratios, and color hexes are defined here and nowhere else, so the editor, the CLI, and
// the project-file loader cannot disagree on what "default" means.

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

/// Enable nesting detection and set strict medium/high boundaries for the number of enclosing
/// control nodes. Consolidated default values below keep host policies aligned.

type NestingThresholds =
    {
        Enabled: bool
        MediumThreshold: int
        HighThreshold: int
    }

/// Enable cyclomatic scoring and set its medium and high count boundaries; findings require strictly
/// exceeding a boundary.
type CyclomaticThresholds =
    {
        Enabled: bool
        MediumThreshold: int
        HighThreshold: int
    }

/// Enable cognitive scoring and set its medium and high count boundaries; findings require strictly
/// exceeding a boundary.
type CognitiveThresholds =
    {
        Enabled: bool
        MediumThreshold: int
        HighThreshold: int
    }

/// Configure file and class responsibility heuristics: function/method/import counts, large-function lines,
/// typed coverage and diversity ratios, naming share, and severity escalation.
type CoherenceThresholds =
    {
        Enabled: bool
        LargeFunctionLines: int
        MaxLargeFunctions: int
        SingleDomainNameShare: float
        MaxTypeDiversityRatio: float
        MinTypedCoverage: float
        SiblingOpenThreshold: int
        ImportBreadthThreshold: int
        HighImportBreadthThreshold: int
        // Whether TypeScript `import type` statements count toward import breadth and member fan-out.
        CountTypeOnlyImports: bool
        MemberImportFanOutThreshold: int
        UtilsFileFunctionCount: int
        GenericFunctionCount: int
        HighFunctionCount: int
        MethodCountMedium: int
        MethodCountHigh: int
        LargeFunctionSeverityMultiplier: float
    }

/// Enable conditional-chain suggestions and require at least MinBranches branches before checking a common
/// discriminant.
type MatchOpportunityThresholds = { Enabled: bool; MinBranches: int }

/// A 0..1 ratio threshold with a high-water mark and minimum item count for error-handling regions.
///
/// decision: the error-shadowing share is a 0..1 ratio (like coherence's SingleDomainNameShare), so it
/// shares that float shape rather than an int count — a percentage of a function's body has no natural
/// integer unit, and a project should be able to retune exactly where "most of this function is error
/// handling" begins without editing detector code.
type ErrorShadowingModeThresholds =
    {
        Threshold: float
        HighThreshold: float
        MinItems: int
    }

/// Limit each individual recovery body independently of its function share.
type RecoveryBlockThresholds = { MaxLines: int }

/// Configure the error-boundary family and its independent recovery rules.
type ErrorShadowingThresholds =
    {
        Enabled: bool
        ProtectedScope: ErrorShadowingModeThresholds
        Recovery: ErrorShadowingModeThresholds
        // Switches the broad-protected-scope rule alone; Enabled above switches the whole family.
        ProtectedScopeEnabled: bool
        RecoveryDominanceEnabled: bool
        OversizedRecoveryBlockEnabled: bool
        RecoveryBlock: RecoveryBlockThresholds
    }

/// Enable parameterCount scoring and set its medium and high count boundaries; findings require strictly
/// exceeding a boundary.
type ParameterCountThresholds =
    {
        Enabled: bool
        MediumThreshold: int
        HighThreshold: int
    }

/// Enable-only options for primitive obsession, which has no tunable threshold.
///
/// decision: primitive obsession has no tunable threshold, so its options record is just the
/// enable flag — a uniform shape that lets the pipeline guard every detector identically.
type PrimitiveObsessionThresholds = { Enabled: bool }

/// Configure opaque boolean detection and whether intentional test literals are included.
type OpaqueBooleanThresholds =
    {
        Enabled: bool
        IncludeTestFiles: bool
    }

/// Enable the advisory for checks whose result loses the checked property.
type ParseDontValidateThresholds = { Enabled: bool }
/// Enable the advisory for boolean operators used as statement-level control flow.
type LogicalControlFlowThresholds = { Enabled: bool }
/// Enable guard-clause and conditional-inversion suggestions.
type InversionThresholds = { Enabled: bool }

/// Enable literal-number checks, exempt exact numeric allowlist values, and optionally include test code.
type MagicNumberOptions =
    {
        Enabled: bool
        Allowlist: float list
        IncludeTestFiles: bool
    }

/// Enable repeated decision-string checks, set the minimum occurrence count, exempt exact allowlist text,
/// and optionally include test code.
type MagicStringOptions =
    {
        Enabled: bool
        MinDuplicates: int
        Allowlist: string list
        IncludeTestFiles: bool
    }

/// Host-independent settings supplied once per analysis request.
type AnalyzeOptions =
    {
        Nesting: NestingThresholds
        Cyclomatic: CyclomaticThresholds
        Cognitive: CognitiveThresholds
        Coherence: CoherenceThresholds
        MatchOpportunity: MatchOpportunityThresholds
        ParameterCount: ParameterCountThresholds
        MagicNumber: MagicNumberOptions
        MagicString: MagicStringOptions
        PrimitiveObsession: PrimitiveObsessionThresholds
        OpaqueBoolean: OpaqueBooleanThresholds
        ParseDontValidate: ParseDontValidateThresholds
        LogicalControlFlow: LogicalControlFlowThresholds
        Inversion: InversionThresholds
        ErrorShadowing: ErrorShadowingThresholds
    }

/// The built-in detector thresholds, allowlists, and severity shares applied when no project config exists.
///
/// decision: default nesting thresholds 3/5 mark the point where active conditions strain working memory.
/// decision: default cyclomatic thresholds 10/15 distinguish many paths from urgent extraction work.
/// decision: default cognitive thresholds 15/25 align the nesting-weighted metric with SonarSource defaults.
/// decision: coherence uses large-function count rather than raw function count because F# modules often have many small functions.
/// decision: the function-count sprawl thresholds (8 for utils/helper/common-named files, 12 generic, 15 high-severity) and the large-function severity multiplier are configurable so a project can retune exactly where sprawl is flagged without editing detector code.
/// decision: the god-class method-count bars (15 medium / 25 high) are configurable for the same reason — a project can retune where a single type's responsibility sprawl is flagged without editing the class-relatedness detector.
/// decision: magic-detector test files stay exempt by default because their literals are usually intentional.
/// decision: parameter-count thresholds 5/8 mark the point where callers can no longer recall argument order without the signature.
let defaultAnalyzeOptions =
    {
        Nesting =
            {
                Enabled = true
                MediumThreshold = 3
                HighThreshold = 5
            }
        Cyclomatic =
            {
                Enabled = true
                MediumThreshold = 10
                HighThreshold = 15
            }
        Cognitive =
            {
                Enabled = true
                MediumThreshold = 15
                HighThreshold = 25
            }
        Coherence =
            {
                Enabled = true
                LargeFunctionLines = 20
                MaxLargeFunctions = 5
                SingleDomainNameShare = 0.7
                MaxTypeDiversityRatio = 0.4
                MinTypedCoverage = 0.5
                SiblingOpenThreshold = 7
                ImportBreadthThreshold = 10
                HighImportBreadthThreshold = 15
                CountTypeOnlyImports = true
                MemberImportFanOutThreshold = 10
                UtilsFileFunctionCount = 8
                GenericFunctionCount = 12
                HighFunctionCount = 15
                MethodCountMedium = 15
                MethodCountHigh = 25
                LargeFunctionSeverityMultiplier = 1.5
            }
        MatchOpportunity = { Enabled = true; MinBranches = 3 }
        ParameterCount =
            {
                Enabled = true
                MediumThreshold = 5
                HighThreshold = 8
            }
        PrimitiveObsession = { Enabled = true }
        OpaqueBoolean =
            {
                Enabled = true
                IncludeTestFiles = false
            }
        ParseDontValidate = { Enabled = true }
        LogicalControlFlow = { Enabled = true }
        Inversion = { Enabled = true }
        // decision: protected scope and recovery are different boundary smells, so each gets its own
        // minimum size while retaining the same 50% / 70% severity shares.
        ErrorShadowing =
            {
                Enabled = true
                ProtectedScope =
                    {
                        Threshold = 0.5
                        HighThreshold = 0.7
                        MinItems = 8
                    }
                Recovery =
                    {
                        Threshold = 0.5
                        HighThreshold = 0.7
                        MinItems = 5
                    }
                ProtectedScopeEnabled = true
                RecoveryDominanceEnabled = true
                OversizedRecoveryBlockEnabled = true
                RecoveryBlock = { MaxLines = 20 }
            }
        MagicNumber =
            {
                Enabled = true
                Allowlist = [ 0.0; 1.0; -1.0; 2.0 ]
                IncludeTestFiles = false
            }
        MagicString =
            {
                Enabled = true
                MinDuplicates = 2
                Allowlist = [ ""; "utf-8"; "__main__" ]
                IncludeTestFiles = false
            }
    }

/// Shared default NestingThresholds values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultNestingThresholds = defaultAnalyzeOptions.Nesting

/// Shared default CyclomaticThresholds values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultCyclomaticThresholds = defaultAnalyzeOptions.Cyclomatic

/// Shared default CognitiveThresholds values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultCognitiveThresholds = defaultAnalyzeOptions.Cognitive

/// Shared default CoherenceThresholds values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultCoherenceThresholds = defaultAnalyzeOptions.Coherence

/// Shared default MatchOpportunityThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultMatchOpportunityThresholds = defaultAnalyzeOptions.MatchOpportunity

/// Shared default ParameterCountThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultParameterCountThresholds = defaultAnalyzeOptions.ParameterCount

/// Shared default PrimitiveObsessionThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultPrimitiveObsessionThresholds = defaultAnalyzeOptions.PrimitiveObsession

/// Shared default OpaqueBooleanThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultOpaqueBooleanThresholds = defaultAnalyzeOptions.OpaqueBoolean

/// Shared default LogicalControlFlowThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultLogicalControlFlowThresholds = defaultAnalyzeOptions.LogicalControlFlow

/// Shared default InversionThresholds values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultInversionThresholds = defaultAnalyzeOptions.Inversion

/// Shared default ErrorShadowingThresholds values projected from defaultAnalyzeOptions, so individual
/// consumers use the same policy as whole-document analysis.
let defaultErrorShadowingThresholds = defaultAnalyzeOptions.ErrorShadowing

/// Shared default MagicNumberOptions values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultMagicNumberOptions = defaultAnalyzeOptions.MagicNumber

/// Shared default MagicStringOptions values projected from defaultAnalyzeOptions, so individual consumers
/// use the same policy as whole-document analysis.
let defaultMagicStringOptions = defaultAnalyzeOptions.MagicString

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

/// ---------------------------------------------------------------------------
/// b) Load .esaconfig.json over those defaults. Fable-safe fs + path bindings via the FsPath/Paths
/// facade (the Esaignore.fs idiom), so one file drives both the editor and CI.
/// ---------------------------------------------------------------------------

let configFileName = ".esaconfig.json"

/// A parsed project config: an optional field per section, so a key cannot be transposed with
/// its value and an absent key simply falls back to the default during merge. Public so the extension's
/// combined reader (Configuration.fs) can layer these values under vscode settings before merging.
type FileNesting =
    {
        MediumThreshold: int option
        HighThreshold: int option
    }

/// Optional project-file overrides for cyclomatic medium and high thresholds; absent values retain
/// defaults.
type FileCyclomatic =
    {
        MediumThreshold: int option
        HighThreshold: int option
    }

/// Optional project-file overrides for cognitive medium and high thresholds; absent values retain defaults.
type FileCognitive =
    {
        MediumThreshold: int option
        HighThreshold: int option
    }

/// Optional project-file overrides for coherence counts and ratios; each absent field preserves its
/// consolidated default.
type FileCoherence =
    {
        LargeFunctionLines: int option
        MaxLargeFunctions: int option
        SingleDomainNameShare: float option
        MaxTypeDiversityRatio: float option
        MinTypedCoverage: float option
        SiblingOpenThreshold: int option
        ImportBreadthThreshold: int option
        HighImportBreadthThreshold: int option
        CountTypeOnlyImports: bool option
        MemberImportFanOutThreshold: int option
        UtilsFileFunctionCount: int option
        GenericFunctionCount: int option
        HighFunctionCount: int option
        MethodCountMedium: int option
        MethodCountHigh: int option
        LargeFunctionSeverityMultiplier: float option
    }

/// Optional project minimum branch count for conditional-chain suggestions.
type FileMatchOpportunity = { MinBranches: int option }

/// Optional project ratio boundaries and minimum item count for one protected or recovery-region mode.
type FileErrorShadowingMode =
    {
        Threshold: float option
        HighThreshold: float option
        MinItems: int option
    }

/// Optional project thresholds for the independent error-boundary rules.
type FileErrorShadowing =
    {
        ProtectedScope: FileErrorShadowingMode
        Recovery: FileErrorShadowingMode
        RecoveryBlockMaxLines: int option
    }

/// Optional project-file overrides for parameterCount medium and high thresholds; absent values retain
/// defaults.
type FileParameterCount =
    {
        MediumThreshold: int option
        HighThreshold: int option
    }

/// Optional numeric exemptions from the project file, merged with structural defaults.
type FileMagicNumber = { Allowlist: float list option }

/// Optional decision-string occurrence threshold and exemptions from the project file.
type FileMagicString =
    {
        MinDuplicates: int option
        Allowlist: string list option
    }

/// Parsed project policy sections whose optional fields distinguish omitted settings from supplied values
/// before merging with defaults.
type FileConfig =
    {
        Nesting: FileNesting
        Cyclomatic: FileCyclomatic
        Cognitive: FileCognitive
        Coherence: FileCoherence
        MatchOpportunity: FileMatchOpportunity
        ErrorShadowing: FileErrorShadowing
        ParameterCount: FileParameterCount
        MagicNumber: FileMagicNumber
        MagicString: FileMagicString
    }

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

/// Read a numeric config field as an optional float, narrowing to int only where the field is declared an int.
///
/// decision: JSON has no int/float distinction at runtime — every number is a JS number — so read all
/// numerics as float (the safe unbox) and narrow to int only where a field is declared an int.
let private readNumber (section: obj option) (key: string) : float option =
    section
    |> Option.bind (fun section -> field section key)
    |> Option.map unbox<float>

/// Read a boolean config field; ConfigSchema has already rejected any non-boolean value.
let private readBool (section: obj option) (key: string) : bool option =
    section
    |> Option.bind (fun section -> field section key)
    |> Option.map unbox<bool>

/// Read an optional array-valued configuration field and expose it as an F# list; this cast does not
/// validate individual element types.
let private readList (section: obj option) (key: string) : obj list option =
    section
    |> Option.bind (fun section -> field section key)
    |> Option.map (fun value -> unbox<obj array> value |> List.ofArray)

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

/// Read supported project threshold fields from the parsed JSON object.
let parseFileConfig (raw: obj) : FileConfig =
    let nesting = field raw "nesting"
    let cyclomatic = field raw "cyclomaticComplexity"
    let cognitive = field raw "cognitiveComplexity"
    let coherence = field raw "coherence"
    let matchOpportunity = field raw "matchOpportunity"
    let errorShadowing = field raw "errorShadowing"

    let protectedScope =
        errorShadowing |> Option.bind (fun section -> field section "protectedScope")

    let recovery =
        errorShadowing |> Option.bind (fun section -> field section "recovery")

    let recoveryBlock =
        errorShadowing |> Option.bind (fun section -> field section "recoveryBlock")

    let parameterCount = field raw "parameterCount"
    let magicNumber = field raw "magicNumber"
    let magicString = field raw "magicString"

    {
        Nesting =
            {
                MediumThreshold = readNumber nesting "mediumThreshold" |> Option.map int
                HighThreshold = readNumber nesting "highThreshold" |> Option.map int
            }
        Cyclomatic =
            {
                MediumThreshold = readNumber cyclomatic "mediumThreshold" |> Option.map int
                HighThreshold = readNumber cyclomatic "highThreshold" |> Option.map int
            }
        Cognitive =
            {
                MediumThreshold = readNumber cognitive "mediumThreshold" |> Option.map int
                HighThreshold = readNumber cognitive "highThreshold" |> Option.map int
            }
        Coherence =
            {
                LargeFunctionLines = readNumber coherence "largeFunctionLines" |> Option.map int
                MaxLargeFunctions = readNumber coherence "maxLargeFunctions" |> Option.map int
                SingleDomainNameShare = readNumber coherence "singleDomainNameShare"
                MaxTypeDiversityRatio = readNumber coherence "maxTypeDiversityRatio"
                MinTypedCoverage = readNumber coherence "minTypedCoverage"
                SiblingOpenThreshold = readNumber coherence "siblingOpenThreshold" |> Option.map int
                ImportBreadthThreshold = readNumber coherence "importBreadthThreshold" |> Option.map int
                HighImportBreadthThreshold = readNumber coherence "highImportBreadthThreshold" |> Option.map int
                CountTypeOnlyImports = readBool coherence "countTypeOnlyImports"
                MemberImportFanOutThreshold = readNumber coherence "memberImportFanOutThreshold" |> Option.map int
                UtilsFileFunctionCount = readNumber coherence "utilsFileFunctionCount" |> Option.map int
                GenericFunctionCount = readNumber coherence "genericFunctionCount" |> Option.map int
                HighFunctionCount = readNumber coherence "highFunctionCount" |> Option.map int
                MethodCountMedium = readNumber coherence "godClassMethodCountMedium" |> Option.map int
                MethodCountHigh = readNumber coherence "godClassMethodCountHigh" |> Option.map int
                LargeFunctionSeverityMultiplier = readNumber coherence "largeFunctionSeverityMultiplier"
            }
        MatchOpportunity =
            {
                MinBranches = readNumber matchOpportunity "minBranches" |> Option.map int
            }
        ErrorShadowing =
            {
                ProtectedScope =
                    {
                        Threshold = readNumber protectedScope "threshold"
                        HighThreshold = readNumber protectedScope "highThreshold"
                        MinItems = readNumber protectedScope "minItems" |> Option.map int
                    }
                Recovery =
                    {
                        Threshold = readNumber recovery "threshold"
                        HighThreshold = readNumber recovery "highThreshold"
                        MinItems = readNumber recovery "minItems" |> Option.map int
                    }
                RecoveryBlockMaxLines = readNumber recoveryBlock "maxLines" |> Option.map int
            }
        ParameterCount =
            {
                MediumThreshold = readNumber parameterCount "mediumThreshold" |> Option.map int
                HighThreshold = readNumber parameterCount "highThreshold" |> Option.map int
            }
        MagicNumber =
            {
                Allowlist = readList magicNumber "allowlist" |> Option.map (List.map unbox<float>)
            }
        MagicString =
            {
                MinDuplicates = readNumber magicString "minDuplicates" |> Option.map int
                Allowlist = readList magicString "allowlist" |> Option.map (List.map unbox<string>)
            }
    }

/// Overlay a parsed project config onto the built-in defaults without dropping structural allowlists.
///
/// decision: a provided allowlist is unioned with the structural/sentinel literals rather than
/// replacing them, so 0/1/-1/2 (magic number) and "" / "utf-8" / "__main__" (magic string) stay
/// exempt no matter what a project sets — matching how the extension already extends its baseline.
let mergeOptions (defaults: AnalyzeOptions) (file: FileConfig) : AnalyzeOptions =
    let structuralMagicNumberAllowlist = defaults.MagicNumber.Allowlist

    /// Union supplied numeric exemptions with structural defaults and remove duplicates.
    let unionWithStructuralMagicNumber provided =
        structuralMagicNumberAllowlist
        @ (provided
           |> List.filter (fun value -> not (List.contains value structuralMagicNumberAllowlist)))

    let structuralMagicStringAllowlist = defaults.MagicString.Allowlist

    /// Union supplied string exemptions with structural defaults and remove duplicates.
    let unionWithStructuralMagicString provided =
        structuralMagicStringAllowlist
        @ (provided
           |> List.filter (fun value -> not (List.contains value structuralMagicStringAllowlist)))

    {
        Nesting =
            { defaults.Nesting with
                MediumThreshold = Option.defaultValue defaults.Nesting.MediumThreshold file.Nesting.MediumThreshold
                HighThreshold = Option.defaultValue defaults.Nesting.HighThreshold file.Nesting.HighThreshold
            }
        Cyclomatic =
            { defaults.Cyclomatic with
                MediumThreshold =
                    Option.defaultValue defaults.Cyclomatic.MediumThreshold file.Cyclomatic.MediumThreshold
                HighThreshold = Option.defaultValue defaults.Cyclomatic.HighThreshold file.Cyclomatic.HighThreshold
            }
        Cognitive =
            { defaults.Cognitive with
                MediumThreshold = Option.defaultValue defaults.Cognitive.MediumThreshold file.Cognitive.MediumThreshold
                HighThreshold = Option.defaultValue defaults.Cognitive.HighThreshold file.Cognitive.HighThreshold
            }
        Coherence =
            {
                Enabled = defaults.Coherence.Enabled
                LargeFunctionLines =
                    Option.defaultValue defaults.Coherence.LargeFunctionLines file.Coherence.LargeFunctionLines
                MaxLargeFunctions =
                    Option.defaultValue defaults.Coherence.MaxLargeFunctions file.Coherence.MaxLargeFunctions
                SingleDomainNameShare =
                    Option.defaultValue defaults.Coherence.SingleDomainNameShare file.Coherence.SingleDomainNameShare
                MaxTypeDiversityRatio =
                    Option.defaultValue defaults.Coherence.MaxTypeDiversityRatio file.Coherence.MaxTypeDiversityRatio
                MinTypedCoverage =
                    Option.defaultValue defaults.Coherence.MinTypedCoverage file.Coherence.MinTypedCoverage
                SiblingOpenThreshold =
                    Option.defaultValue defaults.Coherence.SiblingOpenThreshold file.Coherence.SiblingOpenThreshold
                ImportBreadthThreshold =
                    Option.defaultValue defaults.Coherence.ImportBreadthThreshold file.Coherence.ImportBreadthThreshold
                HighImportBreadthThreshold =
                    Option.defaultValue
                        defaults.Coherence.HighImportBreadthThreshold
                        file.Coherence.HighImportBreadthThreshold
                CountTypeOnlyImports =
                    Option.defaultValue defaults.Coherence.CountTypeOnlyImports file.Coherence.CountTypeOnlyImports
                MemberImportFanOutThreshold =
                    Option.defaultValue
                        defaults.Coherence.MemberImportFanOutThreshold
                        file.Coherence.MemberImportFanOutThreshold
                UtilsFileFunctionCount =
                    Option.defaultValue defaults.Coherence.UtilsFileFunctionCount file.Coherence.UtilsFileFunctionCount
                GenericFunctionCount =
                    Option.defaultValue defaults.Coherence.GenericFunctionCount file.Coherence.GenericFunctionCount
                HighFunctionCount =
                    Option.defaultValue defaults.Coherence.HighFunctionCount file.Coherence.HighFunctionCount
                MethodCountMedium =
                    Option.defaultValue defaults.Coherence.MethodCountMedium file.Coherence.MethodCountMedium
                MethodCountHigh = Option.defaultValue defaults.Coherence.MethodCountHigh file.Coherence.MethodCountHigh
                LargeFunctionSeverityMultiplier =
                    Option.defaultValue
                        defaults.Coherence.LargeFunctionSeverityMultiplier
                        file.Coherence.LargeFunctionSeverityMultiplier
            }
        MatchOpportunity =
            { defaults.MatchOpportunity with
                MinBranches =
                    Option.defaultValue defaults.MatchOpportunity.MinBranches file.MatchOpportunity.MinBranches
            }
        // decision: enable/disable is host-only (like the threshold-less detectors), so a project can
        // retune only the thresholds via .esaconfig.json — never switch the rule off from a repo config.
        ErrorShadowing =
            { defaults.ErrorShadowing with
                ProtectedScope =
                    {
                        Threshold =
                            Option.defaultValue
                                defaults.ErrorShadowing.ProtectedScope.Threshold
                                file.ErrorShadowing.ProtectedScope.Threshold
                        HighThreshold =
                            Option.defaultValue
                                defaults.ErrorShadowing.ProtectedScope.HighThreshold
                                file.ErrorShadowing.ProtectedScope.HighThreshold
                        MinItems =
                            Option.defaultValue
                                defaults.ErrorShadowing.ProtectedScope.MinItems
                                file.ErrorShadowing.ProtectedScope.MinItems
                    }
                Recovery =
                    {
                        Threshold =
                            Option.defaultValue
                                defaults.ErrorShadowing.Recovery.Threshold
                                file.ErrorShadowing.Recovery.Threshold
                        HighThreshold =
                            Option.defaultValue
                                defaults.ErrorShadowing.Recovery.HighThreshold
                                file.ErrorShadowing.Recovery.HighThreshold
                        MinItems =
                            Option.defaultValue
                                defaults.ErrorShadowing.Recovery.MinItems
                                file.ErrorShadowing.Recovery.MinItems
                    }
                RecoveryBlock =
                    {
                        MaxLines =
                            Option.defaultValue
                                defaults.ErrorShadowing.RecoveryBlock.MaxLines
                                file.ErrorShadowing.RecoveryBlockMaxLines
                    }
            }
        ParameterCount =
            { defaults.ParameterCount with
                MediumThreshold =
                    Option.defaultValue defaults.ParameterCount.MediumThreshold file.ParameterCount.MediumThreshold
                HighThreshold =
                    Option.defaultValue defaults.ParameterCount.HighThreshold file.ParameterCount.HighThreshold
            }
        MagicNumber =
            { defaults.MagicNumber with
                Allowlist =
                    (Option.defaultValue [] file.MagicNumber.Allowlist)
                    |> unionWithStructuralMagicNumber
            }
        MagicString =
            { defaults.MagicString with
                MinDuplicates = Option.defaultValue defaults.MagicString.MinDuplicates file.MagicString.MinDuplicates
                Allowlist =
                    (Option.defaultValue [] file.MagicString.Allowlist)
                    |> unionWithStructuralMagicString
            }
        // decision: enable/disable is host-only, never a project-file value, so these four threshold-less
        // detectors pass their built-in defaults straight through the merge untouched.
        PrimitiveObsession = defaults.PrimitiveObsession
        OpaqueBoolean = defaults.OpaqueBoolean
        ParseDontValidate = defaults.ParseDontValidate
        LogicalControlFlow = defaults.LogicalControlFlow
        Inversion = defaults.Inversion
    }

/// Convert parsed JSON into options while retaining the selected file's error context.
///
/// decision: unknown keys and wrongly typed values are errors, not ignored input. A misspelled section
/// would otherwise leave the default threshold in force while the project believes its own policy applies.
let private optionsFromConfig (Path filePath) (raw: obj) : Result<AnalyzeOptions, ConfigError> =
    match Energy.Core.ConfigSchema.configProblems raw with
    | [] ->
        try
            raw |> parseFileConfig |> mergeOptions defaultAnalyzeOptions |> Ok
        with error ->
            Error(ConfigInvalid(filePath, string<exn> error))
    | problems -> Error(ConfigInvalid(filePath, String.concat "; " problems))

/// Resolve `.esaconfig.json` upward from a directory and overlay it on the defaults.
///
/// decision: precedence is `defaults < .esaconfig.json`, so a project file configures the same
/// detector details for the editor and CI.
let loadAnalyzeOptions (startDir: Path) : Result<AnalyzeOptions, ConfigError> =
    match findConfigFile startDir with
    | None -> Ok defaultAnalyzeOptions
    | Some path -> readConfigDocument path |> Result.bind (optionsFromConfig path)

/// Load config from an explicit file path instead of searching upward for one.
///
/// decision: an explicit file must exist and parse successfully, so a typo in --config cannot
/// quietly switch a CI run to built-in thresholds.
let loadAnalyzeOptionsFromConfigPath (path: Path) : Result<AnalyzeOptions, ConfigError> =
    readConfigDocument path |> Result.bind (optionsFromConfig path)
