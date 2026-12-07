// # GrammarTests
//
// This suite exercises analysis-module caching scenarios; each case describes the positive
// result, exemption, boundary, or failure contract it protects. Tests are registered by Main.fs.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.GrammarTests

open System.Collections.Generic

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Grammar

/// Run the named grammar caching and initialization scenarios below; each case describes the positive
/// result, exemption, boundary, or failure contract it protects.
let tests =
    testList (
        "Extension grammar loading",
        [
            testAsync (
                "a failed load leaves no in-flight entry and a later request retries",
                fun _ ->
                    toAsync (
                        task {
                            let context: GrammarContext =
                                {
                                    ExtensionPath = "/nonexistent-energy-state-extension"
                                    LoadedLanguages = Dictionary()
                                    InFlightLoads = Dictionary()
                                }

                            let! first = getOrLoadLanguage "python" context

                            match first with
                            | Error _ -> ()
                            | Ok _ -> failwith "Expected grammar loading to fail"

                            assertThat context.InFlightLoads.Count (isEqualTo 0)

                            let! second = getOrLoadLanguage "python" context

                            match second with
                            | Error _ -> ()
                            | Ok _ -> failwith "Expected grammar retry to fail at the same missing path"

                            assertThat context.InFlightLoads.Count (isEqualTo 0)
                        }
                    )
            )
            testAsync (
                "an unknown language is a successful absence",
                fun _ ->
                    toAsync (
                        task {
                            let context: GrammarContext =
                                {
                                    ExtensionPath = "/nonexistent-energy-state-extension"
                                    LoadedLanguages = Dictionary()
                                    InFlightLoads = Dictionary()
                                }

                            let! loaded = getOrLoadLanguage "plaintext" context

                            match loaded with
                            | Ok None -> ()
                            | _ -> failwith "Expected an unsupported language to load nothing"
                        }
                    )
            )
        ]
    )
