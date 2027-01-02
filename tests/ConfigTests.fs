// # ConfigTests
//
// This suite exercises finding, layering, and checking the project file; each case describes the positive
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

// node:os tmpdir supplies isolated temporary files; Core.FsPath performs their writes so tests use
// the same filesystem boundary as product code. Import (not Emit) is used because the test bundle is
// ESM, where `require` is absent.

/// Read Node's temporary directory for isolated configuration-file inputs.
[<Import("tmpdir", "node:os")>]
let private osTmpDir () : string = nativeOnly

/// Give each configuration test its own temporary input path.
let private tempConfigPath () =
    Path(osTmpDir () + "/esa-config-test-" + Guid.NewGuid().ToString("N") + ".json")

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
            "files are named from the checkout or configuration file at or above the project root",
            fun _ ->
                let root = tempProjectTree ()
                let tests = joinPath root (Path "packages/app/src")
                writeTextFile (joinPath root (Path ".git")) "gitdir: elsewhere"

                assertThat (namingRoot tests) (isEqualTo root)
                writeTextFile (joinPath root (Path("packages/app/" + configFileName))) "{}"
                assertThat (namingRoot tests) (isEqualTo (joinPath root (Path "packages/app")))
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

                match readConfigDocument appFile with
                | Error error -> failwith (configErrorMessage error)
                | Ok document ->
                    assertThat
                        (Fable.Core.JS.JSON.stringify document)
                        (isEqualTo
                            """{"nesting":{"mediumThreshold":2,"highThreshold":4},"magicNumber":{"allowlist":[1024,3600,42]},"extends":"../../.esaconfig.json"}""")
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

                match readConfigDocument appFile with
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

/// Run the named configuration scenarios below; each case describes the positive
/// result, exemption, boundary, or failure contract it protects.
let tests =
    testList (
        "Config: finding, reading, and checking the project file",
        colorsTests
        @ projectRootTests
        @ extendsTests
        @ [
            test (
                "malformed project config is an error instead of default thresholds",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path "{bad"

                    match readConfigDocument path with
                    | Error(ConfigInvalid _) -> ()
                    | _ -> failwith "Expected malformed configuration to fail"
            )
            test (
                "a JSON array is not a project configuration",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path "[]"

                    match readConfigDocument path with
                    | Error(ConfigInvalid _) -> ()
                    | _ -> failwith "Expected a JSON object"
            )
            test (
                "a misspelled section is an error naming the key and the accepted keys",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path """{"nestng":{"mediumThreshold":2}}"""

                    match readConfigDocument path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "unknown key \"nestng\"") isTrue
                        assertThat (message.Contains "nesting") isTrue
                    | _ -> failwith "Expected an unknown-key error"
            )
            test (
                "a misspelled nested key is reported by its dotted path",
                fun _ ->
                    let path = tempConfigPath ()
                    writeTextFile path """{"oversizedBlock":{"lowTreshold":3}}"""

                    match readConfigDocument path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "unknown key \"oversizedBlock.lowTreshold\"") isTrue
                    | _ -> failwith "Expected an unknown-key error"
            )
            test (
                "every wrongly typed value is reported in one error",
                fun _ ->
                    let path = tempConfigPath ()

                    writeTextFile
                        path
                        """{"nesting":{"mediumThreshold":"3","highThreshold":4.5},"magicString":{"allowlist":["a",1]},"coherence":[]}"""

                    match readConfigDocument path with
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

                    match readConfigDocument path with
                    | Error(ConfigInvalid(_, message)) ->
                        assertThat (message.Contains "\"coherence.countTypeOnlyImports\" must be true or false") isTrue
                    | _ -> failwith "Expected a quoted boolean to fail"
            )
            test (
                "a file that sets every supported key loads, including $schema and null values",
                fun _ ->
                    let path = tempConfigPath ()

                    writeTextFile
                        path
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
  "oversizedBlock": { "lowThreshold": 8, "mediumThreshold": 12, "highThreshold": 20 },
  "magicNumber": { "allowlist": [1024, 0.5] },
  "magicString": { "minDuplicates": 4, "allowlist": ["pending"] }
}"""

                    match readConfigDocument path with
                    | Ok _ -> ()
                    | Error error -> failwith (configErrorMessage error)
            )
            test (
                "missing explicit config is an error",
                fun _ ->
                    match readConfigDocument (tempConfigPath ()) with
                    | Error(ConfigNotFound _) -> ()
                    | _ -> failwith "Expected missing configuration to fail"
            )
        ]
    )
