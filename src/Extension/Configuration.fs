// # Configuration
//
// Configuration is resolved for the document or export resource before editor-only settings are applied.
// Folder ownership prevents one workspace folder from supplying another document's thresholds; unscoped
// reads use the first folder. Inside a folder, the nearest `.esaconfig.json` above the document owns it.
// Core/Config.fs finds and validates the project file, ConfigurationValues.fs reads the editor's switches,
// and the analysis module applies both.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.Configuration

open Energy.Core.AnalysisError
open Energy.Core.Config
open Energy.Core.Paths
open Energy.Extension.ConfigurationValues
open Energy.Extension.Vscode.Document
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Workspace

/// Read a detector or color setting for a specific resource.
let private setting resource section key fallback =
    getConfigurationFor workspace ("energyStateAnalyzer." + section) resource
    |> fun configuration -> getConfigurationValue configuration key fallback

/// Read a top-level setting from the base energyStateAnalyzer configuration object.
///
/// decision: top-level settings live directly under energyStateAnalyzer (no sub-section), so the
/// global reader reads the base configuration object rather than a namespaced one.
let private globalSetting resource key fallback =
    getConfigurationFor workspace "energyStateAnalyzer" resource
    |> fun configuration -> getConfigurationValue configuration key fallback

/// Return the first workspace folder's filesystem path, or None when no folders are open.
let private workspaceRoot () =
    workspaceFolders workspace
    |> Option.ofObj
    |> Option.filter (fun folders -> not (isNull folders))
    |> Option.map (fun folders -> unbox<obj array> folders)
    |> Option.filter (fun folders -> folders.Length > 0)
    |> Option.map (fun folders -> workspaceFolderUri folders.[0] |> uriFsPath |> Path)

/// The project a resource belongs to inside its workspace folder, or None for a standalone document.
///
/// decision: configuration, `.esaignore` and the path the analysis sees all come from this one root, so a
/// monorepo package with its own `.esaconfig.json` gets the same findings in the editor as a scan run
/// from that package.
let projectRoot resource =
    let filePath = uriFsPath resource |> Path

    workspaceFolderFor workspace resource
    |> Option.ofObj
    |> Option.map (workspaceFolderUri >> uriFsPath >> Path)
    |> Option.map (fun folder -> projectRootFor folder filePath)

/// Resolve project configuration from the requested resource, avoiding cross-folder thresholds.
let private rootFor resource =
    if isNull resource then
        workspaceRoot ()
    else
        projectRoot resource

/// Bind every setting lookup to the same resource as the project configuration.
let private reader resource =
    {
        Bool = setting resource
        Float = setting resource
        String = setting resource
        GlobalBool = globalSetting resource
    }

/// The project's configuration document for a folder, or null when no file governs it.
///
/// decision: the file is validated here by Core/Config.fs before the document is handed on, so a broken
/// file is reported with the path and wording users already know, once, and not per analyzed file.
let private configDocumentFor (root: Path) : Result<obj, AnalysisError> =
    match findConfigFile root with
    | None -> Ok null
    | Some path ->
        loadAnalyzeOptionsFromConfigPath path
        |> Result.bind (fun _ -> readConfigDocument path)
        |> Result.mapError (configErrorMessage >> ConfigurationFailed)

/// Read the project configuration and the editor's switches for the document or export folder.
let readAnalysisSettingsFor resource : Result<AnalysisSettings, AnalysisError> =
    rootFor resource
    |> Option.map configDocumentFor
    |> Option.defaultValue (Ok null)
    |> Result.map (fun config ->
        {
            Config = config
            Switches = ConfigurationValues.readSwitches (reader resource)
        })

/// Read editor-only energy colors from the host settings.
///
/// decision: colors stay a VS Code setting — this reads them from the host only, never from .esaconfig.json.
let getEnergyColors () =
    ConfigurationValues.readEnergyColors (reader null)

/// Default editor policy honors ignore patterns unless the includeFixtures setting explicitly overrides
/// them.
let private defaultIncludeFixtures = false

/// Report whether magic-detector fixtures should be included, named for clarity at the call site.
///
/// decision: name the boolean so it is not passed positionally as an opaque literal at the call site.
let includeFixtures resource =
    getConfigurationFor workspace "energyStateAnalyzer" resource
    |> fun configuration -> getConfigurationValue configuration "includeFixtures" defaultIncludeFixtures
