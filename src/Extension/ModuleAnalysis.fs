// # ModuleAnalysis
//
// Analyzes source through a loaded analysis module: builds the JSON request, sends it, and reads the
// findings out of the response. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.ModuleAnalysis

open Fable.Core.JS
open Fable.Core.JsInterop

open Energy.Core.AnalysisError
open Energy.Core.Paths
open Energy.Extension.ConfigurationValues
open Energy.Extension.LoadedLanguage
open Energy.Extension.ModuleReport

/// The JSON request an analysis module expects (crates/esa-wasm/src/request.rs).
let private requestText (settings: AnalysisSettings) (Path fileName) (source: string) : string =
    createObj
        [
            "fileName" ==> fileName
            "source" ==> source
            "config" ==> settings.Config
            "includeTestFiles" ==> settings.Switches.IncludeTestFiles
            "disabled" ==> List.toArray settings.Switches.Disabled
            "enabled" ==> List.toArray settings.Switches.Enabled
        ]
    |> JSON.stringify

/// Analyze source with a loaded module under the given settings.
///
/// decision: findings arrive detached, as data; no syntax tree crosses the module boundary, so nothing
/// here has a lifetime to manage.
let analyzeSourceWith (settings: AnalysisSettings) (loaded: LoadedLanguage) fileName source =
    request loaded (requestText settings (Path fileName) source)
    |> Result.mapError (fun message -> AnalysisFailed(fileName, message))
    |> Result.bind (violationsFromResponse fileName)
