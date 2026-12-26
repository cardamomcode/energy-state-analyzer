// # ConfigurationValues
//
// An injected setting reader separates editor configuration effects from policy mapping. The project
// configuration file stays authoritative for thresholds and allowlists; the settings only switch checks
// off and include test files. Colors are read independently from editor settings with Core defaults, allowing direct
// tests without a VS Code host.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.ConfigurationValues

open Energy.Core.Config

/// Injected setting accessors with caller-provided fallbacks: section/key readers for booleans, numbers,
/// and text, plus a root-level boolean reader for cross-detector toggles.
type SettingReader =
    {
        Bool: string -> string -> bool -> bool
        Float: string -> string -> float -> float
        String: string -> string -> string -> string
        // decision: a top-level (non-namespaced) boolean reader for settings that apply across
        // detectors, e.g. includeTestFiles, which governs magic and opaque boolean literals.
        GlobalBool: string -> bool -> bool
    }

/// The checks an editor can switch off, each named by its settings section
/// (`energyStateAnalyzer.<name>.enabled`). The analysis modules accept the same names.
///
/// decision: magic numbers and magic strings are separate switches although both report the `magic`
/// rule, because the settings have always offered them separately.
let switchNames =
    [
        "nesting"
        "cyclomaticComplexity"
        "cognitiveComplexity"
        "coherence"
        "matchOpportunity"
        "parameterCount"
        "primitiveObsession"
        "parseDontValidate"
        "opaqueBoolean"
        "logicalControlFlow"
        "inversion"
        "oversizedBlock"
        "impedanceMismatch"
        "magicNumber"
        "magicString"
    ]

/// The checks that run only when their setting switches them on. The analysis modules hold the same
/// list (`OPT_IN_RULES` in crates/esa-core/src/options.rs).
///
/// decision: a new check whose findings have not been judged on enough code starts here, so that it adds
/// no findings to a project that has not asked for it.
let optInSwitchNames = [ "impedanceMismatch" ]

/// What the editor's settings ask of an analysis, beyond the project configuration file.
type AnalysisSwitches =
    {
        /// The checks switched off, by settings section.
        Disabled: string list
        /// The opt-in checks switched on, by settings section.
        Enabled: string list
        /// Whether magic literals and opaque booleans are also reported in test files.
        IncludeTestFiles: bool
    }

/// Whether a check runs when no setting says so: every check does, except an opt-in one.
let private enabledByDefault name =
    not (List.contains name optInSwitchNames)

/// Test files are left out unless the setting includes them.
let private testFilesIncludedByDefault = false

/// Read which checks are switched off or on and whether test files are included. Every check but an
/// opt-in one is on, and test files are left out, unless a setting says otherwise.
let readSwitches (reader: SettingReader) : AnalysisSwitches =
    let isOn name =
        reader.Bool name "enabled" (enabledByDefault name)

    {
        Disabled =
            switchNames
            |> List.filter (fun name -> enabledByDefault name && not (isOn name))
        Enabled = optInSwitchNames |> List.filter isOn
        IncludeTestFiles = reader.GlobalBool "includeTestFiles" testFilesIncludedByDefault
    }

/// Everything an analysis module is told besides the source: the project's configuration document and
/// the editor's switches.
type AnalysisSettings =
    {
        /// The parsed `.esaconfig.json` that governs the resource, or null when there is none.
        Config: obj
        Switches: AnalysisSwitches
    }

/// Read editor-only color settings, pulling defaults from Core.Config.
///
/// decision: colors stay a VS Code setting (not read from .esaconfig.json) — this mapping still pulls
/// its defaults from Core.Config, but the values themselves are host-only.
let readEnergyColors (reader: SettingReader) : EnergyColors =
    let color = reader.String "colors"

    {
        HighEnergy = color "highEnergy" defaultEnergyColors.HighEnergy
        MediumEnergy = color "mediumEnergy" defaultEnergyColors.MediumEnergy
        LowEnergy = color "lowEnergy" defaultEnergyColors.LowEnergy
        BackgroundOpacity = reader.Float "colors" "backgroundOpacity" defaultEnergyColors.BackgroundOpacity
    }
