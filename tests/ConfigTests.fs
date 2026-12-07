// # ConfigTests
//
// This suite exercises configuration defaults and merging scenarios; each case describes the positive
// result, exemption, boundary, or failure contract it protects. Tests are registered by Main.fs.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.ConfigTests

open System
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test
open Fable.Core

open Energy.Core.Config
open Energy.Core.FsPath
open Energy.Core.Paths

// These pin the single source of truth in Config.fs. Every default threshold, magic option, and
// color hex is declared once there, and the tests assert that one definition.

// node:os tmpdir supplies isolated temporary files; Core.FsPath performs their writes so tests use
// the same filesystem boundary as product code. Import (not Emit) is used because the test bundle is
// ESM, where `require` is absent.

/// Read Node's temporary directory for isolated configuration-file inputs.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

// Write a temp .esaconfig.json and load it through the public parse+merge path, so every assertion
// covers defaults overlaid by the project file — the same resolution both hosts perform.
/// Give each configuration test its own temporary input path.
let private tempConfigPath () =
    Path(osTmpDir () + "/esa-config-test-" + Guid.NewGuid().ToString("N") + ".json")

/// Write JSON to a unique temporary path and load it through the public configuration boundary. Fail the
/// test on a typed config error; this helper leaves the temporary file on disk.
let private loadTempConfig (json: string) : AnalyzeOptions =
    let path = tempConfigPath ()

    writeTextFile path json

    match loadAnalyzeOptionsFromConfigPath path with
    | Ok options -> options
    | Error error -> failwith (configErrorMessage error)

/// Pin consolidated detector defaults so policy changes require an explicit expectation update.
let defaultsTests =
    [
        testAsync (
            "nesting thresholds default 3/5",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultNestingThresholds.MediumThreshold (isEqualTo 3)
                        assertThat defaultNestingThresholds.HighThreshold (isEqualTo 5)
                    }
                )
        )
        testAsync (
            "cyclomatic thresholds default 10/15",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultCyclomaticThresholds.MediumThreshold (isEqualTo 10)
                        assertThat defaultCyclomaticThresholds.HighThreshold (isEqualTo 15)
                    }
                )
        )
        testAsync (
            "cognitive thresholds default 15/25",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultCognitiveThresholds.MediumThreshold (isEqualTo 15)
                        assertThat defaultCognitiveThresholds.HighThreshold (isEqualTo 25)
                    }
                )
        )
        testAsync (
            "coherence defaults",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultCoherenceThresholds.LargeFunctionLines (isEqualTo 20)
                        assertThat defaultCoherenceThresholds.MaxLargeFunctions (isEqualTo 5)
                        assertThat defaultCoherenceThresholds.SingleDomainNameShare (isEqualTo 0.7)
                        assertThat defaultCoherenceThresholds.MaxTypeDiversityRatio (isEqualTo 0.4)
                        assertThat defaultCoherenceThresholds.MinTypedCoverage (isEqualTo 0.5)
                        assertThat defaultCoherenceThresholds.SiblingOpenThreshold (isEqualTo 7)
                        assertThat defaultCoherenceThresholds.ImportBreadthThreshold (isEqualTo 10)
                        assertThat defaultCoherenceThresholds.HighImportBreadthThreshold (isEqualTo 15)
                        assertThat defaultCoherenceThresholds.CountTypeOnlyImports isTrue
                        assertThat defaultCoherenceThresholds.MemberImportFanOutThreshold (isEqualTo 10)
                        assertThat defaultCoherenceThresholds.UtilsFileFunctionCount (isEqualTo 8)
                        assertThat defaultCoherenceThresholds.GenericFunctionCount (isEqualTo 12)
                        assertThat defaultCoherenceThresholds.HighFunctionCount (isEqualTo 15)
                        assertThat defaultCoherenceThresholds.MethodCountMedium (isEqualTo 15)
                        assertThat defaultCoherenceThresholds.MethodCountHigh (isEqualTo 25)
                        assertThat defaultCoherenceThresholds.LargeFunctionSeverityMultiplier (isEqualTo 1.5)
                    }
                )
        )
        testAsync (
            "match opportunity defaults",
            fun _ -> toAsync (task { assertThat defaultMatchOpportunityThresholds.MinBranches (isEqualTo 3) })
        )
        testAsync (
            "parameter count thresholds default 5/8",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultParameterCountThresholds.MediumThreshold (isEqualTo 5)
                        assertThat defaultParameterCountThresholds.HighThreshold (isEqualTo 8)
                    }
                )
        )
        testAsync (
            "magic number options default allowlist and flags",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultMagicNumberOptions.Enabled (isTrue)
                        assertThat defaultMagicNumberOptions.IncludeTestFiles (isFalse)
                        assertThat (defaultMagicNumberOptions.Allowlist |> List.contains 0.0) (isTrue)
                        assertThat (defaultMagicNumberOptions.Allowlist |> List.contains -1.0) (isTrue)
                        assertThat (defaultMagicNumberOptions.Allowlist |> List.contains 2.0) (isTrue)
                    }
                )
        )
        testAsync (
            "magic string options default allowlist and flags",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultMagicStringOptions.Enabled (isTrue)
                        assertThat defaultMagicStringOptions.MinDuplicates (isEqualTo 2)
                        assertThat defaultMagicStringOptions.IncludeTestFiles (isFalse)
                        assertThat (defaultMagicStringOptions.Allowlist |> List.contains "") (isTrue)
                        assertThat (defaultMagicStringOptions.Allowlist |> List.contains "utf-8") (isTrue)
                        assertThat (defaultMagicStringOptions.Allowlist |> List.contains "__main__") (isTrue)
                    }
                )
        )
        // decision: every detector is enabled by default, so the CLI and a fresh workspace run the full
        // suite; disabling is an explicit editor choice, never the silent baseline.
        testAsync (
            "every detector defaults to enabled",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultNestingThresholds.Enabled (isTrue)
                        assertThat defaultCyclomaticThresholds.Enabled (isTrue)
                        assertThat defaultCognitiveThresholds.Enabled (isTrue)
                        assertThat defaultCoherenceThresholds.Enabled (isTrue)
                        assertThat defaultMatchOpportunityThresholds.Enabled (isTrue)
                        assertThat defaultParameterCountThresholds.Enabled (isTrue)
                        assertThat defaultPrimitiveObsessionThresholds.Enabled (isTrue)
                        assertThat defaultOpaqueBooleanThresholds.Enabled (isTrue)
                        assertThat defaultOpaqueBooleanThresholds.IncludeTestFiles (isFalse)
                        assertThat defaultLogicalControlFlowThresholds.Enabled (isTrue)
                        assertThat defaultInversionThresholds.Enabled (isTrue)
                    }
                )
        )
    ]

// decision: the default amber is declared once here, so the editor and CI can never disagree on it.
/// Pin editor color and opacity defaults independently from project threshold configuration.
let colorsTests =
    [
        testAsync (
            "energy color hexes default to one source",
            fun _ ->
                toAsync (
                    task {
                        assertThat defaultEnergyColors.HighEnergy (isEqualTo "#fb8500")
                        assertThat defaultEnergyColors.MediumEnergy (isEqualTo "#ffb703")
                        assertThat defaultEnergyColors.LowEnergy (isEqualTo "#99dd99")
                        assertThat defaultEnergyColors.BackgroundOpacity (isEqualTo 0.1)
                    }
                )
        )
    ]

// decision: a project file overrides the matching field but leaves every other field at its default,
// so one .esaconfig.json can retune nesting while keeping the built-in cyclomatic/cognitive numbers.
/// Exercise supplied versus absent project settings to protect per-field precedence over defaults.
let mergePrecedenceTests =
    [
        testAsync (
            "a provided threshold overrides its default and leaves siblings untouched",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig """{"nesting": {"mediumThreshold": 50}}"""
                        let mediumThreshold = merged.Nesting.MediumThreshold
                        let highThreshold = merged.Nesting.HighThreshold
                        let cyclomaticMedium = merged.Cyclomatic.MediumThreshold

                        assertThat mediumThreshold (isEqualTo 50)
                        // the sibling high threshold was not in the file, so it stays the built-in default of 5.
                        assertThat highThreshold (isEqualTo 5)
                        // an unrelated section keeps its own default rather than picking up the nesting override.
                        assertThat cyclomaticMedium (isEqualTo 10)
                    }
                )
        )

        testAsync (
            "a provided coherence ratio overrides only that field",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig """{"coherence": {"maxLargeFunctions": 8}}"""
                        let maxLargeFunctions = merged.Coherence.MaxLargeFunctions
                        let largeFunctionLines = merged.Coherence.LargeFunctionLines

                        assertThat maxLargeFunctions (isEqualTo 8)
                        assertThat largeFunctionLines (isEqualTo 20)
                    }
                )
        )

        testAsync (
            "a provided sibling-open threshold overrides only that field",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig """{"coherence": {"siblingOpenThreshold": 10}}"""
                        let siblingOpenThreshold = merged.Coherence.SiblingOpenThreshold
                        let maxLargeFunctions = merged.Coherence.MaxLargeFunctions

                        assertThat siblingOpenThreshold (isEqualTo 10)
                        // an unrelated coherence field keeps its built-in default of 5.
                        assertThat maxLargeFunctions (isEqualTo 5)
                    }
                )
        )

        testAsync (
            "a provided import-breadth and member-fan-out threshold override only their fields",
            fun _ ->
                toAsync (
                    task {
                        let merged =
                            loadTempConfig
                                """{"coherence": {"importBreadthThreshold": 20, "memberImportFanOutThreshold": 3}}"""

                        let importBreadthThreshold = merged.Coherence.ImportBreadthThreshold
                        let memberImportFanOutThreshold = merged.Coherence.MemberImportFanOutThreshold
                        let siblingOpenThreshold = merged.Coherence.SiblingOpenThreshold

                        assertThat importBreadthThreshold (isEqualTo 20)
                        assertThat memberImportFanOutThreshold (isEqualTo 3)
                        // unrelated import-coherence fields keep their built-in defaults.
                        assertThat siblingOpenThreshold (isEqualTo 7)
                    }
                )
        )
        testAsync (
            "a provided function-count sprawl threshold overrides only its field",
            fun _ ->
                toAsync (
                    task {
                        let merged =
                            loadTempConfig
                                """{"coherence": {"genericFunctionCount": 20, "highFunctionCount": 30, "utilsFileFunctionCount": 12, "largeFunctionSeverityMultiplier": 2.0}}"""

                        let genericFunctionCount = merged.Coherence.GenericFunctionCount
                        let highFunctionCount = merged.Coherence.HighFunctionCount
                        let utilsFileFunctionCount = merged.Coherence.UtilsFileFunctionCount

                        let largeFunctionSeverityMultiplier =
                            merged.Coherence.LargeFunctionSeverityMultiplier

                        let maxLargeFunctions = merged.Coherence.MaxLargeFunctions
                        let siblingOpenThreshold = merged.Coherence.SiblingOpenThreshold

                        // the four provided function-count sprawl fields take their provided values.
                        assertThat genericFunctionCount (isEqualTo 20)
                        assertThat highFunctionCount (isEqualTo 30)
                        assertThat utilsFileFunctionCount (isEqualTo 12)
                        assertThat largeFunctionSeverityMultiplier (isEqualTo 2.0)
                        // unrelated coherence fields keep their built-in defaults.
                        assertThat maxLargeFunctions (isEqualTo 5)
                        assertThat siblingOpenThreshold (isEqualTo 7)
                    }
                )
        )

        testAsync (
            "a provided god-class method-count threshold overrides only that field",
            fun _ ->
                toAsync (
                    task {
                        let merged =
                            loadTempConfig
                                """{"coherence": {"godClassMethodCountMedium": 20, "godClassMethodCountHigh": 30}}"""

                        let methodCountMedium = merged.Coherence.MethodCountMedium
                        let methodCountHigh = merged.Coherence.MethodCountHigh
                        let highFunctionCount = merged.Coherence.HighFunctionCount
                        let maxLargeFunctions = merged.Coherence.MaxLargeFunctions

                        // the two provided god-class bars take their provided values.
                        assertThat methodCountMedium (isEqualTo 20)
                        assertThat methodCountHigh (isEqualTo 30)
                        // unrelated coherence fields keep their built-in defaults.
                        assertThat highFunctionCount (isEqualTo 15)
                        assertThat maxLargeFunctions (isEqualTo 5)
                    }
                )
        )
        testAsync (
            "a provided parameter count threshold overrides only that field",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig """{"parameterCount": {"mediumThreshold": 10}}"""
                        let mediumThreshold = merged.ParameterCount.MediumThreshold
                        let highThreshold = merged.ParameterCount.HighThreshold

                        assertThat mediumThreshold (isEqualTo 10)
                        // the sibling high threshold was not in the file, so it stays the built-in default of 8.
                        assertThat highThreshold (isEqualTo 8)
                    }
                )
        )
    ]

// decision: a provided allowlist is UNIONED with the structural/sentinel literals, never replacing
// them — so 0/1/-1/2 and "" / "utf-8" / "__main__" stay exempt no matter what a project sets.
/// Verify project literal exemptions extend structural defaults rather than silently replacing them.
let allowlistUnioningTests =
    [
        testAsync (
            "magic number keeps structural literals when the file omits an allowlist",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig "{}"
                        let magicNumberAllowlist = merged.MagicNumber.Allowlist

                        assertThat (magicNumberAllowlist |> List.contains 0.0) (isTrue)
                        assertThat (magicNumberAllowlist |> List.contains 1.0) (isTrue)
                        assertThat (magicNumberAllowlist |> List.contains -1.0) (isTrue)
                        assertThat (magicNumberAllowlist |> List.contains 2.0) (isTrue)
                    }
                )
        )

        testAsync (
            "magic string unions a provided allowlist with the structural literals",
            fun _ ->
                toAsync (
                    task {
                        let merged = loadTempConfig """{"magicString": {"allowlist": ["custom"]}}"""
                        let magicStringAllowlist = merged.MagicString.Allowlist

                        assertThat (magicStringAllowlist |> List.contains "custom") (isTrue)
                        assertThat (magicStringAllowlist |> List.contains "") (isTrue)
                        assertThat (magicStringAllowlist |> List.contains "utf-8") (isTrue)
                        assertThat (magicStringAllowlist |> List.contains "__main__") (isTrue)
                    }
                )
        )
    ]

/// Create a unique temporary directory with a `packages/app/src` subtree for project-root discovery.
let private tempProjectTree () =
    let root =
        resolvePath (Path(osTmpDir () + "/esa-project-root-test-" + Guid.NewGuid().ToString("N")))

    ensureDirectory (joinPath root (Path "packages/app/src"))
    root

/// Pin how the editor finds the project a document belongs to inside its workspace folder.
let projectRootTests =
    [
        test (
            "a nested .esaconfig.json makes its folder the project root of the files below it",
            fun _ ->
                let root = tempProjectTree ()
                let app = joinPath root (Path "packages/app")
                writeTextFile (joinPath app (Path configFileName)) "{}"

                assertThat (projectRootFor root (joinPath app (Path "src/main.ts"))) (isEqualTo app)
        )
        test (
            "a .esaconfig.json beside the file makes that folder the project root",
            fun _ ->
                let root = tempProjectTree ()
                let source = joinPath root (Path "packages/app/src")
                writeTextFile (joinPath source (Path configFileName)) "{}"
                writeTextFile (joinPath root (Path "packages/app/.esaconfig.json")) "{}"

                assertThat (projectRootFor root (joinPath source (Path "main.ts"))) (isEqualTo source)
        )
        test (
            "without a nested .esaconfig.json the workspace folder stays the project root",
            fun _ ->
                let root = tempProjectTree ()

                assertThat (projectRootFor root (joinPath root (Path "packages/app/src/main.ts"))) (isEqualTo root)
        )
        test (
            "a .esaconfig.json above the workspace folder does not move the project root",
            fun _ ->
                let root = tempProjectTree ()
                let packages = joinPath root (Path "packages")
                writeTextFile (joinPath root (Path configFileName)) "{}"

                assertThat (projectRootFor packages (joinPath packages (Path "app/src/main.ts"))) (isEqualTo packages)
                assertThat (projectRootFor packages packages) (isEqualTo packages)
        )
    ]

/// The JSON text of a root configuration and of the `packages/app` one below it.
type private ExtendingFiles = { Base: string; App: string }

/// A temporary tree holding the two files; returns their paths, the root's first.
let private extendingTree (files: ExtendingFiles) =
    let root = tempProjectTree ()
    let baseFile = joinPath root (Path configFileName)
    let appFile = joinPath root (Path("packages/app/" + configFileName))
    writeTextFile baseFile files.Base
    writeTextFile appFile files.App
    baseFile, appFile

/// Pin how a configuration builds on the file it names with `extends`.
let extendsTests =
    [
        test (
            "an extending file is laid over the file it names relative to itself",
            fun _ ->
                let _, appFile =
                    extendingTree
                        {
                            Base =
                                """{"nesting":{"mediumThreshold":2,"highThreshold":6},"magicNumber":{"allowlist":[1024,3600]}}"""
                            App =
                                """{"extends":"../../.esaconfig.json","nesting":{"highThreshold":4},"magicNumber":{"allowlist":[3600,42]}}"""
                        }

                match loadAnalyzeOptionsFromConfigPath appFile with
                | Error error -> failwith (configErrorMessage error)
                | Ok options ->
                    assertThat options.Nesting.MediumThreshold (isEqualTo 2)
                    assertThat options.Nesting.HighThreshold (isEqualTo 4)

                    for number in [ 1024.0; 3600.0; 42.0 ] do
                        assertThat (List.contains number options.MagicNumber.Allowlist) isTrue
        )
        test (
            "the document handed to the analysis modules is the layered one",
            fun _ ->
                let _, appFile =
                    extendingTree
                        {
                            Base = """{"nesting":{"mediumThreshold":2,"highThreshold":6}}"""
                            App = """{"extends":"../../.esaconfig.json","nesting":{"highThreshold":4}}"""
                        }

                match readConfigDocument appFile with
                | Error error -> failwith (configErrorMessage error)
                | Ok document ->
                    assertThat
                        (Fable.Core.JS.JSON.stringify document)
                        (isEqualTo
                            """{"nesting":{"mediumThreshold":2,"highThreshold":4},"extends":"../../.esaconfig.json"}""")
        )
        test (
            "a problem in an extended file names it and the file that extends it",
            fun _ ->
                let (Path baseName), (Path appName as appFile) =
                    extendingTree
                        {
                            Base = """{"nestng":{}}"""
                            App = """{"extends":"../../.esaconfig.json"}"""
                        }

                match loadAnalyzeOptionsFromConfigPath appFile with
                | Ok _ -> failwith "expected an error"
                | Error error ->
                    let message = configErrorMessage error

                    assertThat
                        (message.StartsWith(
                            "Invalid configuration " + baseName + ": unknown key \"nestng\"",
                            StringComparison.Ordinal
                        ))
                        isTrue

                    assertThat (message.EndsWith("(extended by " + appName + ")", StringComparison.Ordinal)) isTrue
        )
        test (
            "a missing extended file and a file that extends itself are errors",
            fun _ ->
                let baseFile, appFile =
                    extendingTree
                        {
                            Base = """{"extends":"packages/app/.esaconfig.json"}"""
                            App = """{"extends":"../../.esaconfig.json"}"""
                        }

                match readConfigDocument baseFile with
                | Ok _ -> failwith "expected an error"
                | Error error ->
                    assertThat ((configErrorMessage error).Contains "\"extends\" leads back to this file") isTrue

                writeTextFile appFile """{"extends":"absent.json"}"""

                match readConfigDocument appFile with
                | Error(ConfigNotFound _) -> ()
                | other -> failwith $"expected a missing file, got %A{other}"
        )
    ]

/// Run the named configuration defaults and merging scenarios below; each case describes the positive
/// result, exemption, boundary, or failure contract it protects.
let tests =
    testList (
        "Config: single source of truth",
        defaultsTests
        @ colorsTests
        @ mergePrecedenceTests
        @ allowlistUnioningTests
        @ projectRootTests
        @ extendsTests
        @ [
            test (
                "malformed project config is an error instead of default thresholds",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path "{bad"

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid _) -> ()
                    | _ -> failwith "Expected malformed configuration to fail"
            )
            test (
                "a JSON array is not a project configuration",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path "[]"

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid _) -> ()
                    | _ -> failwith "Expected a JSON object"
            )
            test (
                "a misspelled section is an error naming the key and the accepted keys",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path """{"nestng":{"mediumThreshold":2}}"""

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "unknown key \"nestng\"") isTrue
                        assertThat (message.Contains "nesting") isTrue
                    | _ -> failwith "Expected an unknown-key error"
            )
            test (
                "a misspelled nested key is reported by its dotted path",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path """{"errorShadowing":{"recovery":{"minItem":3}}}"""

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "unknown key \"errorShadowing.recovery.minItem\"") isTrue
                    | _ -> failwith "Expected an unknown-key error"
            )
            test (
                "every wrongly typed value is reported in one error",
                fun _ ->
                    let path = tempConfigPath ()

                    writeTextFile
                        path
                        """{"nesting":{"mediumThreshold":"3","highThreshold":4.5},"magicString":{"allowlist":["a",1]},"coherence":[]}"""

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "\"nesting.mediumThreshold\" must be an integer") isTrue
                        assertThat (message.Contains "\"nesting.highThreshold\" must be an integer") isTrue
                        assertThat (message.Contains "\"magicString.allowlist\" must be an array of strings") isTrue
                        assertThat (message.Contains "\"coherence\" must be an object") isTrue
                    | _ -> failwith "Expected wrongly typed values to fail"
            )
            test (
                "a quoted boolean is rejected rather than read as true",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path """{"coherence":{"countTypeOnlyImports":"false"}}"""

                    match loadAnalyzeOptionsFromConfigPath path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "\"coherence.countTypeOnlyImports\" must be true or false") isTrue
                    | _ -> failwith "Expected a quoted boolean to fail"
            )
            test (
                "a file that sets every supported key loads, including $schema and null values",
                fun _ ->
                    let merged =
                        loadTempConfig
                            """{
  "$schema": "./esaconfig.schema.json",
  "nesting": { "mediumThreshold": 2, "highThreshold": null },
  "cyclomaticComplexity": { "mediumThreshold": 8, "highThreshold": 12 },
  "cognitiveComplexity": { "mediumThreshold": 12, "highThreshold": 20 },
  "parameterCount": { "mediumThreshold": 4, "highThreshold": 6 },
  "coherence": {
    "largeFunctionLines": 30, "maxLargeFunctions": 6, "singleDomainNameShare": 0.6,
    "maxTypeDiversityRatio": 0.5, "minTypedCoverage": 0.4, "siblingOpenThreshold": 9,
    "importBreadthThreshold": 12, "highImportBreadthThreshold": 20, "memberImportFanOutThreshold": 7,
    "countTypeOnlyImports": false,
    "utilsFileFunctionCount": 9, "genericFunctionCount": 20, "highFunctionCount": 30,
    "godClassMethodCountMedium": 12, "godClassMethodCountHigh": 22, "largeFunctionSeverityMultiplier": 2
  },
  "matchOpportunity": { "minBranches": 4 },
  "errorShadowing": {
    "protectedScope": { "threshold": 0.6, "highThreshold": 0.8, "minItems": 9 },
    "recovery": { "threshold": 0.6, "highThreshold": 0.8, "minItems": 6 },
    "recoveryBlock": { "maxLines": 25 }
  },
  "magicNumber": { "allowlist": [1024, 0.5] },
  "magicString": { "minDuplicates": 4, "allowlist": ["pending"] }
}"""

                    assertThat merged.Nesting.MediumThreshold (isEqualTo 2)
                    assertThat merged.Nesting.HighThreshold (isEqualTo defaultNestingThresholds.HighThreshold)
                    assertThat merged.Coherence.MethodCountHigh (isEqualTo 22)
                    assertThat merged.Coherence.CountTypeOnlyImports isFalse
                    assertThat merged.ErrorShadowing.RecoveryBlock.MaxLines (isEqualTo 25)
                    assertThat merged.MagicString.MinDuplicates (isEqualTo 4)
            )
            test (
                "missing explicit config is an error",
                fun _ ->
                    match loadAnalyzeOptionsFromConfigPath (tempConfigPath ()) with
                    | Error(ConfigNotFound _) -> ()
                    | _ -> failwith "Expected missing configuration to fail"
            )
            testAsync (
                "error shadowing modes override independently",
                fun _ ->
                    toAsync (
                        task {
                            let merged =
                                loadTempConfig
                                    """{"errorShadowing":{"protectedScope":{"minItems":11},"recovery":{"threshold":0.6},"recoveryBlock":{"maxLines":12}}}"""

                            assertThat merged.ErrorShadowing.ProtectedScope.MinItems (isEqualTo 11)
                            assertThat merged.ErrorShadowing.ProtectedScope.Threshold (isEqualTo 0.5)
                            assertThat merged.ErrorShadowing.RecoveryBlock.MaxLines (isEqualTo 12)
                            assertThat merged.ErrorShadowing.Recovery.MinItems (isEqualTo 5)
                            assertThat merged.ErrorShadowing.Recovery.Threshold (isEqualTo 0.6)
                        }
                    )
            )
        ]
    )
