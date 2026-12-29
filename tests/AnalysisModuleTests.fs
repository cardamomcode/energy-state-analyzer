// # AnalysisModuleTests
//
// This suite loads the packaged analysis modules and analyzes source through them, as the extension does.
// It needs the modules built into `modules/` (`npm run modules`), so it is its own suite: `npm test` runs
// it, and CI runs it only where the modules are built.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.AnalysisModuleTests

open System.Collections.Generic

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.AnalysisError
open Energy.Core.FsPath
open Energy.Core.Violation
open Energy.Extension.ConfigurationValues
open Energy.Extension.ModuleAnalysis
open Energy.Extension.Grammar
open Energy.Extension.Hotspots.Requests
open Energy.Extension.Hotspots.Exchange

/// A context that loads modules from the repository's `modules/` directory.
let private context () : GrammarContext =
    {
        ExtensionPath = cwd ()
        LoadedLanguages = Dictionary()
        InFlightLoads = Dictionary()
    }

/// Settings with no project file and the given checks switched off.
let private settingsWithout disabled : AnalysisSettings =
    {
        Config = null
        Switches =
            {
                Disabled = disabled
                Enabled = []
                IncludeTestFiles = false
            }
    }

let private loadOrFail languageId grammar =
    task {
        let! loaded = getOrLoadLanguage languageId grammar

        match loaded with
        | Ok(Some language) -> return language
        | Ok None -> return failwith ("No analysis module for " + languageId)
        | Error error -> return failwith (analysisErrorMessage error + " (run `npm run modules` first)")
    }

/// The types of the findings for source analyzed under the given settings.
let private typesOf settings loaded fileName source =
    match analyzeSourceWith settings loaded fileName source with
    | Ok violations -> violations |> List.map (fun violation -> violation.Type)
    | Error error -> failwith (analysisErrorMessage error)

let private pythonSource =
    "def f(a, b, c, d, e, g, h, i):\n    if a == \"abc\":\n        return 42\n    if b == \"abc\":\n        return 1\n    return 0\n"

/// Run the named analysis-module scenarios below.
let tests =
    testList (
        "Extension analysis modules",
        [
            testAsync (
                "source is analyzed through the module of its language",
                fun _ ->
                    toAsync (
                        task {
                            let! python = loadOrFail "python" (context ())

                            assertThat
                                (typesOf (settingsWithout []) python "src/a.py" pythonSource)
                                (isEqualTo [ Parameters; Magic; Magic ])
                        }
                    )
            )
            testAsync (
                "a switched-off check reports nothing, and numbers and strings switch separately",
                fun _ ->
                    toAsync (
                        task {
                            let! python = loadOrFail "python" (context ())

                            let types disabled =
                                typesOf (settingsWithout disabled) python "src/a.py" pythonSource

                            assertThat (types [ "parameterCount" ]) (isEqualTo [ Magic; Magic ])
                            assertThat (types [ "magicNumber" ]) (isEqualTo [ Parameters; Magic ])
                            assertThat (types [ "magicNumber"; "magicString"; "parameterCount" ]) (isEqualTo [])
                        }
                    )
            )
            testAsync (
                "the hotspots module says which git log to run and ranks what it returns",
                fun _ ->
                    toAsync (
                        task {
                            let! loaded = getOrLoadHotspots (context ())

                            let history =
                                match loaded with
                                | Ok module' -> module'
                                | Error error ->
                                    failwith (analysisErrorMessage error + " (run `npm run modules` first)")

                            let arguments = askArguments history "3.months"

                            assertThat
                                (arguments |> Result.map (fun git -> List.take 2 git.Log))
                                (isEqualTo (Ok [ "log"; "--since=3.months" ]))

                            let present =
                                askWindow
                                    history
                                    {
                                        Since = "3.mnths"
                                        Output = "--max-age=100\n"
                                        Now = 100.0
                                    }

                            assertThat present Result.isError

                            let log = "\u0001bb\u0000\n3\t1\ta.py\u0000\u0001aa\u0000\n1\t0\ta.py\u0000"

                            let files =
                                [
                                    {
                                        File = "a.py"
                                        Findings = [ { Type = "nesting"; Severity = "high" } ]
                                    }
                                ]

                            let candidates =
                                askCandidates
                                    history
                                    {
                                        Since = "3.months"
                                        Log = log
                                        Prefix = ""
                                        IgnoredRevisions = ""
                                        MinCommits = 2
                                        MaxFilesPerCommit = 50
                                        Files = []
                                    }

                            let onlyChanged = candidates = Ok(Set.singleton "a.py")
                            assertThat onlyChanged isTrue

                            let ranked =
                                askRanking
                                    history
                                    {
                                        Since = "3.months"
                                        Log = log
                                        Prefix = ""
                                        IgnoredRevisions = ""
                                        MinCommits = 2
                                        MaxFilesPerCommit = 50
                                        Files = files
                                    }
                                |> Result.map (fun report ->
                                    report.Hotspots
                                    |> List.map (fun found -> found.FilePath, found.Commits, found.Weight))

                            assertThat ranked (isEqualTo (Ok [ "a.py", 2, 18 ]))
                        }
                    )
            )
            testAsync (
                "an opt-in check reports only when the editor switches it on",
                fun _ ->
                    toAsync (
                        task {
                            let! python = loadOrFail "python" (context ())

                            let source =
                                "def find(key):\n    return key\n\n\na = find(x).strip()\nb = find(y).strip()\nc = find(z).strip()\n"

                            let switchedOn =
                                { settingsWithout [] with
                                    Switches =
                                        {
                                            Disabled = []
                                            Enabled = optInSwitchNames
                                            IncludeTestFiles = false
                                        }
                                }

                            assertThat (typesOf (settingsWithout []) python "src/a.py" source) (isEqualTo [])
                            assertThat (typesOf switchedOn python "src/a.py" source) (isEqualTo [ ImpedanceMismatch ])
                        }
                    )
            )
            testAsync (
                "every editor switch is a name the module knows",
                fun _ ->
                    toAsync (
                        task {
                            let! python = loadOrFail "python" (context ())

                            assertThat
                                (typesOf (settingsWithout switchNames) python "src/a.py" pythonSource)
                                (isEqualTo [])
                        }
                    )
            )
            testAsync (
                "TypeScript and TSX share one module, which parses each by its file name",
                fun _ ->
                    toAsync (
                        task {
                            let grammar = context ()
                            let! plain = loadOrFail "typescript" grammar
                            let! react = loadOrFail "typescriptreact" grammar
                            assertThat grammar.LoadedLanguages.Count (isEqualTo 1)

                            let syntaxErrors loaded fileName source =
                                typesOf (settingsWithout []) loaded fileName source
                                |> List.filter (fun kind -> kind = SyntaxError)

                            assertThat (syntaxErrors plain "a.ts" "const value = <string>input;\n") (isEqualTo [])
                            assertThat (syntaxErrors react "a.tsx" "const view = <div />;\n") (isEqualTo [])
                            assertThat (syntaxErrors plain "a.ts" "const view = <div />;\n") (isEqualTo [ SyntaxError ])
                        }
                    )
            )
            testAsync (
                "a request the module rejects is a failure, and the module still answers the next one",
                fun _ ->
                    toAsync (
                        task {
                            let! python = loadOrFail "python" (context ())

                            match
                                analyzeSourceWith (settingsWithout [ "no-such-check" ]) python "src/a.py" pythonSource
                            with
                            | Error(AnalysisFailed _) -> ()
                            | other -> failwith ("Expected an analysis failure, got " + string other)

                            assertThat
                                (typesOf (settingsWithout []) python "src/a.py" pythonSource)
                                (isEqualTo [ Parameters; Magic; Magic ])
                        }
                    )
            )
        ]
    )
