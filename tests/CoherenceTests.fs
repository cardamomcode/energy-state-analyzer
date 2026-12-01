// # CoherenceTests
//
// This suite exercises file and class coherence scenarios; each case describes the positive result,
// exemption, boundary, or failure contract it protects. Tests are registered by Main.fs. Shared parsing
// and fixture assertions live in TestUtils.fs, while named case descriptions below state the protected
// outcomes.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.CoherenceTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Violation
open Energy.Core.LanguageAdapter
open Energy.Core.Analyze
open Energy.Languages
open Energy.Tests.TestUtils

// decision: coherence is a whole-file metric (function count, large-function count, import count),
// unlike every other detector here — it can't be exercised with a "clean version + flagged version in
// one file" fixture, so each scenario gets its own file instead. This mirrors coherence.test.ts: two
// language blocks, one over every supported language and one (class-relatedness only) over those
// that have a real class construct — F# has no classDefinitionNodeTypes, so it's excluded rather than
// given empty fixtures.

/// Select only whole-file coherence findings from complete pipeline output.
let private coherenceHits (violations: EnergyViolation list) : EnergyViolation list =
    violations |> List.filter (fun v -> v.Type = Coherence)

/// Select findings containing at least one supplied message fragment; this is an any-fragment check, not an
/// all-fragments assertion.
let private hitsWithMessage (substrings: string list) (violations: EnergyViolation list) : EnergyViolation list =
    violations
    |> List.filter (fun v -> substrings |> List.exists (fun s -> v.Message.Contains s))

// "flagged" scenarios — assert at least one matching coherence violation is present.
/// Assert that the fixture emits a message containing the large-function threshold wording.
let private assertManyLargeFunctions (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "exceed" ] vs |> List.length > 0) isTrue

/// Assert import-sprawl wording and at least one dependency-surface or sibling-module explanation.
let private assertManyImports (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "Import sprawl" ] vs |> List.length > 0) isTrue

    assertThat
        (hitsWithMessage [ "broad dependency surface"; "sibling modules" ] vs
         |> List.length
            >
            0)
        isTrue

/// Assert at least one expected F# scope-sprawl message fragment is present.
let private assertFSharpImportScopeSprawl (_src: string) (vs: EnergyViolation list) =
    assertThat
        (hitsWithMessage [ "Import scope sprawl"; "Energy.Languages"; "name-resolution risk" ] vs
         |> List.length
            >
            0)
        isTrue

/// Assert at least one expected Kotlin member-fan-out message fragment is present.
let private assertKotlinMemberImportFanOut (_src: string) (vs: EnergyViolation list) =
    assertThat
        (hitsWithMessage [ "Import member fan-out"; "example.services"; "local vocabulary" ] vs
         |> List.length
            >
            0)
        isTrue

/// Assert member-fan-out or local-vocabulary wording is present.
let private assertMemberImportFanOut (_src: string) (vs: EnergyViolation list) =
    assertThat
        (hitsWithMessage [ "Import member fan-out"; "local vocabulary" ] vs
         |> List.length
            >
            0)
        isTrue

/// Assert scope-pollution or wildcard-import wording is present.
let private assertWildcardImportScopePollution (_src: string) (vs: EnergyViolation list) =
    assertThat
        (hitsWithMessage [ "Import scope pollution"; "wildcard import" ] vs
         |> List.length
            >
            0)
        isTrue

// "stays quiet" scenarios — assert no matching coherence violation is present.
/// Assert the fixture has no import-sprawl message, without forbidding unrelated findings.
let private assertNarrowImportsQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "Import sprawl" ] vs |> List.length) (isEqualTo 0)

/// Assert the clean fixture has no coherence findings.
let private assertCleanQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (coherenceHits vs |> List.length) (isEqualTo 0)

/// Assert shared domain types exempt the fixture from coherence findings.
let private assertTypeCohesiveQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (coherenceHits vs |> List.length) (isEqualTo 0)

/// Assert related-class fixtures produce no coherence findings.
let private assertRelatedClassesQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (coherenceHits vs |> List.length) (isEqualTo 0)

/// Assert an exception family remains cohesive through shared inheritance.
let private assertExceptionFamilyQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (coherenceHits vs |> List.length) (isEqualTo 0)

// "flagged" scenarios for the god-class (large-class) sub-check of coherence.
/// Assert a class-diversity finding includes the methods-spanning wording.
let private assertGodClassFlagged (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "methods spanning" ] vs |> List.length > 0) isTrue

// "stays quiet" scenario: a stateless value type with a rich but cohesive combinator API must not be
// flagged as a god class, even though it has more methods than the count bar. A regression guard for
// the "module-like value type used for method chaining" case (e.g. an Option of combinators).
/// Assert a rich but cohesive value-type API has no coherence findings.
let private assertCohesiveValueQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (coherenceHits vs |> List.length) (isEqualTo 0)

/// Assert no methods-spanning finding is produced, without excluding other coherence signals.
let private assertGodClassQuiet (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "methods spanning" ] vs |> List.length) (isEqualTo 0)

// "flagged with the stronger message" scenarios.
/// Assert measured type diversity is explained with unrelated-types wording.
let private assertEntropyDump (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "unrelated types" ] vs |> List.length > 0) isTrue

/// Assert separated class families produce unrelated-groups wording.
let private assertUnrelatedClassesFlagged (_src: string) (vs: EnergyViolation list) =
    assertThat (hitsWithMessage [ "unrelated groups" ] vs |> List.length > 0) isTrue

// A single scenario: a display name, a per-extension fixture filename (without the language dir), and
// the assertion to run after parsing + analyzing. The stem is stored per extension because each
// language uses its own file-name casing (snake_case for Python/C++, camelCase for TypeScript,
// PascalCase for F#/Kotlin), so one shared stem can no longer resolve across all five.
// Built into an async test per language below.
/// Named whole-file scenario with per-extension fixture stems and an assertion receiving source plus
/// complete pipeline findings.
type Scenario =
    {
        Name: string
        Files: Map<string, string>
        Assert: string -> EnergyViolation list -> unit
    }

/// Build an asynchronous test that resolves a language-specific fixture, runs the full pipeline, validates
/// finding locations, then applies the scenario assertion.
let private buildTest (languageLabel: string) (language: LanguageAdapter) (ext: string) (scenario: Scenario) =
    let fixture = language.Id + "/coherence/" + Map.find ext scenario.Files + "." + ext

    testAsync (
        (sprintf "%s: %s" languageLabel scenario.Name),
        (fun _ ->
            toAsync (
                task {
                    let! (sourceCode, tree) = parseFixture language fixture

                    let violations = analyzeFixture sourceCode tree language fixture
                    assertValidPositions violations sourceCode

                    scenario.Assert sourceCode violations
                }
            ))
    )

/// Run the full pipeline on a Python coherence fixture and return its coherence findings.
let private pythonCoherence (fixtureStem: string) =
    task {
        let fixture = "python/coherence/" + fixtureStem + ".py"
        let! source, tree = parseFixture Python.pythonLanguageAdapter fixture
        assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

        let findings = analyzeFixture source tree Python.pythonLanguageAdapter fixture
        assertValidPositions findings source
        return coherenceHits findings
    }

/// Fixtures that once read as sprawl only because the same responsibility was counted several times.
let private countedOnceTests =
    [
        "Python: a function-local import repeated in every method is one imported name", "repeated_local_import"
        "Python: functions defined inside other functions add no file responsibility", "nested_functions"
        "Python: overload stubs count once with their implementation", "overloads"
        "Python: a test file is not judged on function size or helper classes", "tests/test_pipeline"
        "Python: a class that raises and catches another is related to it", "body_reference"
        "Python: standard-library imports are not dependency breadth", "stdlib_imports"
        "Python: functions that hand work to one another are one unit", "collaborating_functions"
        "Python: a module whose functions mostly work on one type is cohesive", "dominant_type"
        "Python: built-in value types are not counted as unrelated types", "builtin_types"
        "Python: overloads pool their types into one responsibility", "overload_family"
        "Python: documentation, comments, and blank lines do not make a function large", "documented_functions"
    ]
    |> List.map (fun (name, fixtureStem) ->
        testAsync (
            name,
            fun _ ->
                toAsync (
                    task {
                        let! hits = pythonCoherence fixtureStem
                        assertThat (hits |> List.map _.Message) (isEqualTo [])
                    }
                )
        ))

/// The code that stays quiet in a test file is still reported under a production name.
let private productionCopyOfTestFile =
    testAsync (
        "Python: the test-file allowance follows the file's role, not its contents",
        fun _ ->
            toAsync (
                task {
                    let! hits = pythonCoherence "pipeline_checks"
                    assertThat (hitsWithMessage [ "7 functions exceed 20 lines" ] hits |> List.length) (isEqualTo 1)
                    assertThat (hitsWithMessage [ "{PipelineError} vs {Recorder}" ] hits |> List.length) (isEqualTo 1)
                }
            )
    )

/// Run the full pipeline on an F# coherence fixture and return its coherence messages.
let private fSharpCoherenceMessages (fixtureStem: string) =
    task {
        let fixture = "fsharp/coherence/" + fixtureStem + ".fs"
        let! source, tree = parseFixture FSharp.fSharpLanguageAdapter fixture
        assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

        let findings = analyzeFixture source tree FSharp.fSharpLanguageAdapter fixture
        assertValidPositions findings source
        return coherenceHits findings |> List.map _.Message
    }

/// Named modules are the author's grouping; the same functions in one flat list are not grouped.
let private nestedModuleTests =
    [
        testAsync (
            "F#: functions grouped into named modules are judged per module",
            fun _ ->
                toAsync (
                    task {
                        let! messages = fSharpCoherenceMessages "NestedModules"
                        assertThat messages (isEqualTo [])
                    }
                )
        )
        testAsync (
            "F#: the same functions in one flat module are still reported",
            fun _ ->
                toAsync (
                    task {
                        let! messages = fSharpCoherenceMessages "FlatModule"
                        assertThat messages.Length (isEqualTo 1)
                        assertThat (messages.Head.Contains "20 functions in one file") isTrue
                    }
                )
        )
    ]

/// One expected coherence finding: its severity, its zero-based line, and text its message must contain.
type private ExpectedFinding =
    {
        Severity: Severity
        Line: int
        Fragments: string list
    }

/// A Python fixture and the coherence findings it must produce, in report order.
type private EvidenceCase =
    {
        Name: string
        Fixture: string
        Expected: ExpectedFinding list
    }

/// Assert a Python fixture's coherence findings match the expectations, in report order.
let private evidenceTest (case: EvidenceCase) =
    let expected = case.Expected

    testAsync (
        case.Name,
        fun _ ->
            toAsync (
                task {
                    let! hits = pythonCoherence case.Fixture

                    assertThat
                        (hits |> List.map (fun hit -> hit.Severity, hit.Line))
                        (isEqualTo (expected |> List.map (fun finding -> finding.Severity, finding.Line)))

                    for hit, finding in List.zip hits expected do
                        let missing = finding.Fragments |> List.filter (hit.Message.Contains >> not)
                        assertThat missing (isEqualTo [])
                }
            )
    )

/// Findings say where the file comes apart, and their severity follows the signal they report.
let private evidenceTests =
    [
        evidenceTest
            {
                Name = "Python: a function-count finding names the groups that never reference one another"
                Fixture = "two_groups"
                Expected =
                    [
                        {
                            Severity = Medium
                            Line = 3
                            Fragments =
                                [
                                    "13 functions in one file."
                                    "They form 6 groups that never reference one another"
                                    "{price_order, apply_discount, add_tax, round_total, …}"
                                    "{render_badge, pick_colour, fit_label, draw_outline}"
                                    "4 stand alone"
                                ]
                        }
                    ]
            }
        evidenceTest
            {
                Name = "Python: measured type diversity past the high bar is high and names the types"
                Fixture = "typed_grab_bag"
                Expected =
                    [
                        {
                            Severity = High
                            Line = 3
                            Fragments =
                                [
                                    "16 functions in one file spanning 16 unrelated types"
                                    "most used: Badge ×1, Cursor ×1, Draft ×1"
                                    "None of them reference one another."
                                ]
                        }
                    ]
            }
        evidenceTest
            {
                Name = "Python: a large-function finding names the longest functions"
                Fixture = "pipeline_checks"
                Expected =
                    [
                        {
                            Severity = Medium
                            Line = 16
                            Fragments =
                                [
                                    "7 functions exceed 20 lines of code; the longest are long_case (22), test_take_case (22)"
                                ]
                        }
                        {
                            Severity = Medium
                            Line = 4
                            Fragments = [ "{PipelineError} vs {Recorder}" ]
                        }
                    ]
            }
        evidenceTest
            {
                Name = "Python: fan-out and breadth are separate findings, each on the import that causes it"
                Fixture = "two_import_signals"
                Expected =
                    [
                        {
                            Severity = Medium
                            Line = 13
                            Fragments = [ "Import member fan-out: 10 declarations from example.services" ]
                        }
                        {
                            Severity = Medium
                            Line = 1
                            Fragments =
                                [
                                    "Import sprawl: 12 distinct modules beyond the standard library"
                                    "Most come from app.core (6), vendor (5)."
                                ]
                        }
                    ]
            }
        evidenceTest
            {
                Name = "Python: fan-out at twice the bar is high"
                Fixture = "wide_fan_out"
                Expected =
                    [
                        {
                            Severity = High
                            Line = 1
                            Fragments = [ "20 declarations from example.services" ]
                        }
                    ]
            }
        evidenceTest
            {
                Name = "Python: a wildcard finding names the scope it opens"
                Fixture = "wildcard_import"
                Expected =
                    [
                        {
                            Severity = Medium
                            Line = 0
                            Fragments = [ "Import scope pollution"; "(example.services)" ]
                        }
                    ]
            }
    ]

/// A count with no measured diversity and no admitting filename stays medium however large.
let private unmeasuredCountStaysMedium =
    testAsync (
        "F#: twenty untyped functions with no evidence of a grab-bag are medium, not high",
        fun _ ->
            toAsync (
                task {
                    let fixture = "fsharp/coherence/FlatModule.fs"
                    let! source, tree = parseFixture FSharp.fSharpLanguageAdapter fixture

                    let severities =
                        analyzeFixture source tree FSharp.fSharpLanguageAdapter fixture
                        |> coherenceHits
                        |> List.map _.Severity

                    assertThat severities (isEqualTo [ Medium ])
                }
            )
    )

/// Each language's standard library is told apart from project and third-party sources.
let private standardLibraryTest =
    test (
        "standard-library sources are recognized per language and nothing else is",
        fun _ ->
            let cases =
                [
                    Python.pythonLanguageAdapter,
                    [ "os"; "os.path"; "collections.abc"; "__future__" ],
                    [ "pyte"; ".os"; "osmium" ]
                    TypeScript.typeScriptLanguageAdapter,
                    [ "node:fs"; "fs/promises"; "path" ],
                    [ "./path"; "react"; "fs-extra" ]
                    FSharp.fSharpLanguageAdapter,
                    [ "System"; "System.IO"; "Microsoft.FSharp.Core" ],
                    [ "SystemX"; "Fable.Core" ]
                    CSharp.cSharpLanguageAdapter, [ "System.Linq" ], [ "Newtonsoft.Json" ]
                    Kotlin.kotlinLanguageAdapter,
                    [ "kotlin.collections"; "java.util" ],
                    [ "kotlinx.coroutines"; "javafx" ]
                    Rust.rustLanguageAdapter, [ "std::collections"; "core"; "alloc::vec" ], [ "crate::std"; "stdx" ]
                    CPlusPlus.cPlusPlusLanguageAdapter,
                    [ "vector"; "cstdint"; "stdio.h" ],
                    [ "boost/asio.hpp"; "mod0.hpp" ]
                    Erlang.erlangLanguageAdapter,
                    [ "kernel/include/file.hrl"; "stdlib/include/assert.hrl" ],
                    [ "cowboy/include/cowboy.hrl" ]
                ]

            for language, standard, other in cases do
                assertThat (standard |> List.filter (language.IsStandardLibraryImport >> not)) (isEqualTo [])
                assertThat (other |> List.filter language.IsStandardLibraryImport) (isEqualTo [])
    )

/// An import finding points at the file's first import, where a reader starts.
let private importAnchorTest =
    testAsync (
        "Python: an import finding is anchored on the first import in the file",
        fun _ ->
            toAsync (
                task {
                    let! hits = pythonCoherence "import_anchor"
                    assertThat (hits |> List.map _.Line) (isEqualTo [ 1 ])
                }
            )
    )

/// A nested class is its own responsibility boundary.
let private nestedClassTest =
    testAsync (
        "Python: a nested class owns its methods instead of lending them to the outer class",
        fun _ ->
            toAsync (
                task {
                    let fixture = "python/coherence/nested_class.py"
                    let! _, tree = parseFixture Python.pythonLanguageAdapter fixture

                    let collected =
                        Energy.Core.CoherenceCollection.collect tree Python.pythonLanguageAdapter fixture

                    let methodNames =
                        collected.Classes
                        |> List.map (fun cls -> cls.Name, cls.Methods |> Seq.choose _.BindingName |> List.ofSeq)

                    assertThat
                        methodNames
                        (isEqualTo
                            [
                                Some "Ledger", [ "balance"; "append" ]
                                Some "Entry", [ "amount"; "memo"; "posted" ]
                            ])
                }
            )
    )

/// A real facade or initializer whose imports either do or do not supply implementation work.
type private ReExportCase =
    {
        Name: string
        Language: LanguageAdapter
        Fixture: string
        ExpectSprawl: bool
    }

/// Run the complete pipeline so a re-export exclusion cannot hide another coherence signal.
let private reExportTest (case: ReExportCase) =
    testAsync (
        case.Name,
        fun _ ->
            toAsync (
                task {
                    let! source, tree = parseFixture case.Language case.Fixture
                    assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

                    let findings = analyzeFixture source tree case.Language case.Fixture
                    assertValidPositions findings source

                    let sprawl = hitsWithMessage [ "Import sprawl" ] findings
                    assertThat (not sprawl.IsEmpty) (isEqualTo case.ExpectSprawl)

                    if not case.ExpectSprawl then
                        assertCleanQuiet source findings
                }
            )
    )

/// Verify a valid boundary fixture has five large callables and stays below the default sprawl limit.
let private docCommentBoundaryTest (languageLabel: string) (language: LanguageAdapter) (fixture: string) =
    testAsync (
        sprintf
            "%s: a following function's doc comment does not count toward the previous function's line total"
            languageLabel,
        fun _ ->
            toAsync (
                task {
                    let! sourceCode, tree = parseFixture language fixture
                    assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

                    let input =
                        {
                            Source = sourceCode
                            Tree = tree
                            Language = language
                            FileName = fixture
                        }

                    let defaultViolations = analyzeFixture sourceCode tree language fixture
                    assertValidPositions defaultViolations sourceCode
                    assertCleanQuiet sourceCode defaultViolations

                    let boundaryThresholds =
                        { defaultThresholds with
                            Coherence =
                                { defaultThresholds.Coherence with
                                    MaxLargeFunctions = 4
                                }
                        }

                    let boundaryViolations = analyzeWith boundaryThresholds input |> _.Violations
                    assertValidPositions boundaryViolations sourceCode

                    let countHits =
                        hitsWithMessage [ "5 functions exceed 20 lines" ] boundaryViolations
                        |> List.length

                    assertThat countHits (isEqualTo 1)
                }
            )
    )

/// One cross-language bound-callable fixture and the responsibilities its grammar can model.
type private BoundCallableCase =
    {
        Label: string
        Language: LanguageAdapter
        Fixture: string
        FreeFunctions: int option
        ClassMethods: int option
        LargeCallables: int
    }

/// Fixtures that combine direct bindings with function-local variables and inline callbacks.
let private boundCallableCases =
    [
        {
            Label = "Python"
            Language = Python.pythonLanguageAdapter
            Fixture = "python/coherence/bound_callables.py"
            FreeFunctions = Some 3
            ClassMethods = Some 3
            LargeCallables = 6
        }
        {
            Label = "TypeScript"
            Language = TypeScript.typeScriptLanguageAdapter
            Fixture = "typescript/coherence/boundCallables.ts"
            FreeFunctions = Some 3
            ClassMethods = Some 3
            LargeCallables = 6
        }
        {
            Label = "F#"
            Language = FSharp.fSharpLanguageAdapter
            Fixture = "fsharp/coherence/BoundCallables.fs"
            FreeFunctions = Some 3
            ClassMethods = None
            LargeCallables = 3
        }
        {
            Label = "Kotlin"
            Language = Kotlin.kotlinLanguageAdapter
            Fixture = "kotlin/coherence/BoundCallables.kt"
            FreeFunctions = Some 3
            ClassMethods = Some 3
            LargeCallables = 6
        }
        {
            Label = "C++"
            Language = CPlusPlus.cPlusPlusLanguageAdapter
            Fixture = "cpp/coherence/bound_callables.cpp"
            FreeFunctions = Some 3
            ClassMethods = Some 3
            LargeCallables = 6
        }
        {
            Label = "C#"
            Language = CSharp.cSharpLanguageAdapter
            Fixture = "csharp/coherence/BoundCallables.cs"
            FreeFunctions = None
            ClassMethods = Some 3
            LargeCallables = 3
        }
    ]

/// Languages where direct static class-bound callables must retain the namespace exemption.
let private staticBoundCallableCases =
    [
        {
            Label = "TypeScript"
            Language = TypeScript.typeScriptLanguageAdapter
            Fixture = "typescript/coherence/staticBoundCallables.ts"
            FreeFunctions = None
            ClassMethods = Some 3
            LargeCallables = 3
        }
        {
            Label = "C++"
            Language = CPlusPlus.cPlusPlusLanguageAdapter
            Fixture = "cpp/coherence/static_bound_callables.cpp"
            FreeFunctions = None
            ClassMethods = Some 3
            LargeCallables = 3
        }
        {
            Label = "C#"
            Language = CSharp.cSharpLanguageAdapter
            Fixture = "csharp/coherence/StaticBoundCallables.cs"
            FreeFunctions = None
            ClassMethods = Some 3
            LargeCallables = 3
        }
    ]

/// Analyze a bound-callable fixture with one focused coherence threshold override.
let private analyzeBoundCallables (case: BoundCallableCase) (coherence: Energy.Core.Config.CoherenceThresholds) =
    task {
        let! sourceCode, tree = parseFixture case.Language case.Fixture
        assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

        let input =
            {
                Source = sourceCode
                Tree = tree
                Language = case.Language
                FileName = case.Fixture
            }

        let thresholds =
            { defaultThresholds with
                Coherence = coherence
            }

        let violations = analyzeWith thresholds input |> _.Violations
        assertValidPositions violations sourceCode
        return violations
    }

/// Verify module-bound callables count while local variables and inline callbacks do not.
let private moduleBoundCallableTest (case: BoundCallableCase) =
    let expectedCount = case.FreeFunctions |> Option.defaultValue 0

    testAsync (
        sprintf "%s: module-bound responsibility count excludes local and inline callables" case.Label,
        fun _ ->
            toAsync (
                task {
                    let coherence =
                        { defaultThresholds.Coherence with
                            UtilsFileFunctionCount = 0
                            GenericFunctionCount = max 0 (expectedCount - 1)
                        }

                    let! violations = analyzeBoundCallables case coherence
                    let expectedMessage = sprintf "%d functions in one file" expectedCount
                    let countHits = hitsWithMessage [ expectedMessage ] violations |> List.length

                    match case.FreeFunctions with
                    | Some _ -> assertThat countHits (isEqualTo 1)
                    | None -> assertThat (coherenceHits violations |> List.length) (isEqualTo 0)
                }
            )
    )

/// Verify class-bound callables count as methods while callbacks nested in methods do not.
let private classBoundCallableTest (case: BoundCallableCase) =
    let expectedCount = case.ClassMethods |> Option.defaultValue 0

    testAsync (
        sprintf "%s: class-bound responsibility count excludes local and inline callables" case.Label,
        fun _ ->
            toAsync (
                task {
                    let coherence =
                        { defaultThresholds.Coherence with
                            MethodCountMedium = max 0 (expectedCount - 1)
                        }

                    let! violations = analyzeBoundCallables case coherence
                    let expectedMessage = sprintf "this class has %d methods spanning" expectedCount
                    let methodHits = hitsWithMessage [ expectedMessage ] violations |> List.length

                    match case.ClassMethods with
                    | Some _ -> assertThat methodHits (isEqualTo 1)
                    | None -> assertThat methodHits (isEqualTo 0)
                }
            )
    )

/// Verify bound callables participate in large-function sprawl without counting implementation closures.
let private largeBoundCallableTest (case: BoundCallableCase) =
    testAsync (
        sprintf "%s: large-callable count includes direct bindings only (%s)" case.Label case.Fixture,
        fun _ ->
            toAsync (
                task {
                    let coherence =
                        { defaultThresholds.Coherence with
                            LargeFunctionLines = 0
                            MaxLargeFunctions = case.LargeCallables - 1
                            LargeFunctionSeverityMultiplier = 10.0
                        }

                    let! violations = analyzeBoundCallables case coherence

                    let expectedMessage = sprintf "%d functions exceed 0 lines" case.LargeCallables

                    let largeHits = hitsWithMessage [ expectedMessage ] violations |> List.length
                    assertThat largeHits (isEqualTo 1)
                }
            )
    )

/// Verify static bound callables remain a function namespace rather than a god class.
let private staticBoundCallableTest (case: BoundCallableCase) =
    testAsync (
        sprintf "%s: all-static bound callables stay outside god-class scoring" case.Label,
        fun _ ->
            toAsync (
                task {
                    let coherence =
                        { defaultThresholds.Coherence with
                            MethodCountMedium = 2
                        }

                    let! violations = analyzeBoundCallables case coherence
                    let methodHits = hitsWithMessage [ "methods spanning" ] violations |> List.length
                    assertThat methodHits (isEqualTo 0)
                }
            )
    )

/// Run the full pipeline on a Rust coherence fixture and return its coherence findings.
let private rustCoherence (fixtureStem: string) =
    task {
        let fixture = "rust/coherence/" + fixtureStem + ".rs"
        let! source, tree = parseFixture Rust.rustLanguageAdapter fixture
        assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

        let findings = analyzeFixture source tree Rust.rustLanguageAdapter fixture
        assertValidPositions findings source
        return coherenceHits findings
    }

/// One Rust fixture and the start of each coherence message it must produce, in report order.
type private RustModuleCase =
    {
        Name: string
        Fixture: string
        Messages: string list
    }

/// Inline modules are boundaries: a test module is judged as a test file, a named module as its own unit.
let private rustModuleTests =
    [
        {
            Name = "Rust: an inline test module's long tests, helper types, and super glob are not findings"
            Fixture = "inline_test_module"
            Messages = []
        }
        {
            Name = "Rust: an inline test module's imports are judged apart from the production imports"
            Fixture = "inline_test_imports"
            Messages = [ "Import sprawl: 11 distinct modules" ]
        }
        {
            Name = "Rust: functions in separate inline modules are judged per module"
            Fixture = "inline_modules"
            Messages = []
        }
        {
            Name = "Rust: one inline module holding every function is still reported"
            Fixture = "flat_module"
            Messages = [ "File coherence warning: 16 functions in one module" ]
        }
    ]
    |> List.map (fun case ->
        testAsync (
            case.Name,
            fun _ ->
                toAsync (
                    task {
                        let! hits = rustCoherence case.Fixture

                        let starts =
                            List.zip (hits |> List.map _.Message |> List.truncate case.Messages.Length) case.Messages
                            |> List.filter (fun (message, expected) ->
                                message.StartsWith(expected, System.StringComparison.Ordinal))

                        assertThat
                            (hits |> List.length, starts.Length)
                            (isEqualTo (case.Messages.Length, case.Messages.Length))
                    }
                )
        ))

/// Keep Rust test code out of the file responsibility count and the size signal, whether it sits in
/// an inline test module or a test file.
let private rustTestFunctionCount =
    testAsync (
        "Rust: test-only functions do not inflate file coherence",
        fun _ ->
            toAsync (
                task {
                    let! source, tree = parseFixture Rust.rustLanguageAdapter "rust/inline_tests.rs"
                    assertThat (Energy.Core.TreeSitter.nodeHasError tree) isFalse

                    let thresholds =
                        { defaultThresholds with
                            Coherence =
                                { defaultThresholds.Coherence with
                                    UtilsFileFunctionCount = 0
                                    GenericFunctionCount = 0
                                    MaxTypeDiversityRatio = 0.0
                                    SingleDomainNameShare = 1.0
                                    LargeFunctionLines = 0
                                    MaxLargeFunctions = 0
                                }
                        }

                    /// Analyze the shared Rust source under the supplied filename so production/test
                    /// classification is the only changing input.
                    let analyze fileName =
                        analyzeWith
                            thresholds
                            {
                                Source = source
                                Tree = tree
                                Language = Rust.rustLanguageAdapter
                                FileName = fileName
                            }
                        |> _.Violations

                    /// Keep only coherence findings describing the free-function responsibility count.
                    let functionCountFindings (violations: EnergyViolation list) =
                        violations
                        |> List.filter (fun finding ->
                            finding.Type = Coherence && finding.Message.Contains("functions in one file"))

                    let productionFindings = analyze "src/lib.rs"
                    let countFindings = functionCountFindings productionFindings
                    assertThat countFindings.Length (isEqualTo 1)
                    assertThat (countFindings.Head.Message.Contains("5 functions in one file")) isTrue

                    assertThat
                        (hitsWithMessage [ "7 functions exceed 0 lines" ] productionFindings
                         |> List.length)
                        (isEqualTo 1)

                    let testFileFindings = analyze "tests/feature.rs"
                    assertThat (functionCountFindings testFileFindings |> List.length) (isEqualTo 0)

                    // A whole test file is judged on its imports only, as inline test modules are in
                    // the production file above, where only the seven production functions are sized.
                    assertThat (coherenceHits testFileFindings |> List.map _.Message) (isEqualTo [])
                }
            )
    )

/// Run the named file and class coherence scenarios below; each case describes the positive result,
/// exemption, boundary, or failure contract it protects.
let tests =
    // decision: the type-cohesive-without-naming fixture is a regression guard for a real false
    // positive — an F#-style module exposing one verb per operation over a shared domain type, no
    // naming cohesion at all, well past the generic 12-function threshold. Confirmed to misfire under
    // the naming-only heuristic before the type-cohesion signal existed (see coherence.ts's decision
    // comments). The relatedClasses/exceptionFamily fixtures guard class-grouping false positives.
    let functionLanguages =
        [
            "Python", Python.pythonLanguageAdapter, "py"
            "TypeScript", TypeScript.typeScriptLanguageAdapter, "ts"
            "F#", FSharp.fSharpLanguageAdapter, "fs"
            "Kotlin", Kotlin.kotlinLanguageAdapter, "kt"
            "C++", CPlusPlus.cPlusPlusLanguageAdapter, "cpp"
        ]

    let classLanguages =
        [
            "Python", Python.pythonLanguageAdapter, "py"
            "TypeScript", TypeScript.typeScriptLanguageAdapter, "ts"
            "Kotlin", Kotlin.kotlinLanguageAdapter, "kt"
            "C++", CPlusPlus.cPlusPlusLanguageAdapter, "cpp"
        ]

    let block1Scenarios: Scenario list =
        [
            {
                Name = "too many large functions is flagged"
                Files =
                    Map.ofList
                        [
                            "py", "many_large_functions"
                            "ts", "manyLargeFunctions"
                            "fs", "ManyLargeFunctions"
                            "kt", "ManyLargeFunctions"
                            "cpp", "many_large_functions"
                        ]
                Assert = assertManyLargeFunctions
            }
            {
                Name = "import sprawl is flagged"
                Files =
                    Map.ofList
                        [
                            "py", "many_imports"
                            "ts", "manyImports"
                            "fs", "ManyImports"
                            "kt", "ManyImports"
                            "cpp", "many_imports"
                        ]
                Assert = assertManyImports
            }
            {
                Name = "many imports from one source stays quiet"
                Files =
                    Map.ofList
                        [
                            "py", "narrow_imports"
                            "ts", "narrowImports"
                            "fs", "NarrowImports"
                            "kt", "NarrowImports"
                            "cpp", "narrow_imports"
                        ]
                Assert = assertNarrowImportsQuiet
            }
            {
                Name = "a small module stays quiet"
                Files = Map.ofList [ "py", "clean"; "ts", "clean"; "fs", "Clean"; "kt", "Clean"; "cpp", "clean" ]
                Assert = assertCleanQuiet
            }
            {
                Name = "a type-cohesive module with no naming cohesion stays quiet"
                Files =
                    Map.ofList
                        [
                            "py", "type_cohesive"
                            "ts", "typeCohesive"
                            "fs", "TypeCohesive"
                            "kt", "TypeCohesive"
                            "cpp", "type_cohesive"
                        ]
                Assert = assertTypeCohesiveQuiet
            }
            {
                Name = "a module with distinct names AND unrelated types gets the stronger entropy-dump message"
                Files =
                    Map.ofList
                        [
                            "py", "entropy_dump"
                            "ts", "entropyDump"
                            "fs", "EntropyDump"
                            "kt", "EntropyDump"
                            "cpp", "entropy_dump"
                        ]
                Assert = assertEntropyDump
            }
        ]

    let block2Scenarios: Scenario list =
        [
            {
                Name = "two classes that construct/return each other stay quiet"
                Files =
                    Map.ofList
                        [
                            "py", "related_classes"
                            "ts", "relatedClasses"
                            "fs", "RelatedClasses"
                            "kt", "RelatedClasses"
                            "cpp", "related_classes"
                        ]
                Assert = assertRelatedClassesQuiet
            }
            {
                Name = "two classes with no shared inheritance, type reference, or naming pattern are flagged"
                Files =
                    Map.ofList
                        [
                            "py", "unrelated_classes"
                            "ts", "unrelatedClasses"
                            "fs", "UnrelatedClasses"
                            "kt", "UnrelatedClasses"
                            "cpp", "unrelated_classes"
                        ]
                Assert = assertUnrelatedClassesFlagged
            }
            {
                Name = "classes sharing a common base with no naming pattern stay quiet"
                Files =
                    Map.ofList
                        [
                            "py", "exception_family"
                            "ts", "exceptionFamily"
                            "fs", "ExceptionFamily"
                            "kt", "ExceptionFamily"
                            "cpp", "exception_family"
                        ]
                Assert = assertExceptionFamilyQuiet
            }
        ]

    // decision: god-class scenarios live over the class-supporting languages only — F# has no class
    // construct, so a per-class metric has nothing to measure there (mirrors block2). The quiet fixture
    // is a regression guard for the "stateless module-like value type used for method chaining" case:
    // many methods over one domain type must stay unflagged.
    let godClassScenarios: Scenario list =
        [
            {
                Name = "a class with many unrelated responsibilities is flagged as a god class"
                Files =
                    Map.ofList
                        [
                            "py", "god_class"
                            "ts", "godClass"
                            "fs", "GodClass"
                            "kt", "GodClass"
                            "cpp", "god_class"
                        ]
                Assert = assertGodClassFlagged
            }
            {
                Name = "a cohesive value type with many combinators stays quiet"
                Files =
                    Map.ofList
                        [
                            "py", "cohesive_value_type"
                            "ts", "cohesiveValueType"
                            "fs", "CohesiveValueType"
                            "kt", "CohesiveValueType"
                            "cpp", "cohesive_value_type"
                        ]
                Assert = assertCohesiveValueQuiet
            }
        ]

    // Build one test per (language, scenario) pair. `block1Scenarios`/`block2Scenarios` are Scenario
    // lists; the language triplets carry the extension as a one-element list so this stays uniform.
    /// Build each scenario for every supplied language/extension combination.
    let buildBlock (langCases: (string * LanguageAdapter * string) list) (scenarios: Scenario list) =
        langCases
        |> List.collect (fun (label, language, ext) -> scenarios |> List.map (fun s -> buildTest label language ext s))

    let block1 = buildBlock functionLanguages block1Scenarios
    let block2 = buildBlock classLanguages block2Scenarios
    let block3 = buildBlock classLanguages godClassScenarios

    let docCommentBoundaryTests =
        [
            "Python", Python.pythonLanguageAdapter, "python/coherence/doc_comment_boundary.py"
            "TypeScript", TypeScript.typeScriptLanguageAdapter, "typescript/coherence/docCommentBoundary.ts"
            "F#", FSharp.fSharpLanguageAdapter, "fsharp/coherence/DocCommentBoundary.fs"
            "Kotlin", Kotlin.kotlinLanguageAdapter, "kotlin/coherence/DocCommentBoundary.kt"
            "C++", CPlusPlus.cPlusPlusLanguageAdapter, "cpp/coherence/doc_comment_boundary.cpp"
        ]
        |> List.map (fun (label, language, fixture) -> docCommentBoundaryTest label language fixture)

    let boundCallableTests =
        boundCallableCases
        |> List.collect (fun case ->
            [
                moduleBoundCallableTest case
                classBoundCallableTest case
                largeBoundCallableTest case
            ])

    let staticBoundCallableTests =
        staticBoundCallableCases
        |> List.collect (fun case -> [ largeBoundCallableTest case; staticBoundCallableTest case ])

    let reExportTests =
        [
            {
                Name = "Rust: public use declarations assemble a mod.rs facade"
                Language = Rust.rustLanguageAdapter
                Fixture = "rust/coherence/facade/mod.rs"
                ExpectSprawl = false
            }
            {
                Name = "Rust: private use declarations in mod.rs retain import sprawl"
                Language = Rust.rustLanguageAdapter
                Fixture = "rust/coherence/private/mod.rs"
                ExpectSprawl = true
            }
            {
                Name = "Rust: public uses alongside implementation work retain import sprawl"
                Language = Rust.rustLanguageAdapter
                Fixture = "rust/coherence/active/mod.rs"
                ExpectSprawl = true
            }
            {
                Name = "Python: static __all__ marks relative imports as exports"
                Language = Python.pythonLanguageAdapter
                Fixture = "python/coherence/facade/__init__.py"
                ExpectSprawl = false
            }
            {
                Name = "Python: implicit imports remain dependencies under strict typing"
                Language = Python.pythonLanguageAdapter
                Fixture = "python/coherence/implicit/__init__.py"
                ExpectSprawl = true
            }
            {
                Name = "Python: same-name aliases mark explicit re-exports"
                Language = Python.pythonLanguageAdapter
                Fixture = "python/coherence/aliases/__init__.py"
                ExpectSprawl = false
            }
            {
                Name = "Python: executable initializer work retains relative import sprawl"
                Language = Python.pythonLanguageAdapter
                Fixture = "python/coherence/active/__init__.py"
                ExpectSprawl = true
            }
            {
                Name = "Python: absolute imports in __init__.py retain import sprawl"
                Language = Python.pythonLanguageAdapter
                Fixture = "python/coherence/absolute/__init__.py"
                ExpectSprawl = true
            }
            {
                Name = "TypeScript: an import-export barrel does not have import sprawl"
                Language = TypeScript.typeScriptLanguageAdapter
                Fixture = "typescript/coherence/barrel/index.ts"
                ExpectSprawl = false
            }
            {
                Name = "TypeScript: a module with implementation work retains import sprawl"
                Language = TypeScript.typeScriptLanguageAdapter
                Fixture = "typescript/coherence/active/index.ts"
                ExpectSprawl = true
            }
            {
                Name = "TypeScript: type-only imports count toward import sprawl by default"
                Language = TypeScript.typeScriptLanguageAdapter
                Fixture = "typescript/coherence/typeOnly/index.ts"
                ExpectSprawl = true
            }
            {
                Name = "TypeScript: imports whose specifiers are each marked type retain import sprawl"
                Language = TypeScript.typeScriptLanguageAdapter
                Fixture = "typescript/coherence/inlineTypeSpecifiers/index.ts"
                ExpectSprawl = true
            }
        ]
        |> List.map reExportTest

    let fSharpScopeSprawl =
        buildTest
            "F#"
            FSharp.fSharpLanguageAdapter
            "fs"
            {
                Name = "sibling opens warn about name resolution"
                Files =
                    Map.ofList
                        [
                            "py", "sibling_imports"
                            "ts", "siblingImports"
                            "fs", "SiblingImports"
                            "kt", "SiblingImports"
                            "cpp", "sibling_imports"
                        ]
                Assert = assertFSharpImportScopeSprawl
            }

    // decision: proves the configured sibling-open threshold actually flows into the detector, not
    // just through Config"s merge — raise it above the fixture"s 7 siblings and the scope-sprawl
    // finding disappears (a count-based import-sprawl remains, since the file still draws from >10
    // distinct modules), lower it below 7 and the sibling message returns.
    let siblingThresholdIsConfigurable =
        testAsync (
            "F#: configured sibling-open threshold controls the scope-sprawl finding",
            fun _ ->
                toAsync (
                    task {
                        let! (sourceCode, tree) =
                            parseFixture FSharp.fSharpLanguageAdapter "fsharp/coherence/SiblingImports.fs"

                        let input =
                            {
                                Source = sourceCode
                                Tree = tree
                                Language = FSharp.fSharpLanguageAdapter
                                FileName = "SiblingImports.fs"
                            }

                        /// Replace sibling-open and import-breadth thresholds while preserving the
                        /// remaining policy.
                        let withThresholds
                            (bars:
                                {|
                                    SiblingOpen: int
                                    ImportBreadth: int
                                |})
                            =
                            { defaultThresholds with
                                Coherence =
                                    { defaultThresholds.Coherence with
                                        SiblingOpenThreshold = bars.SiblingOpen
                                        ImportBreadthThreshold = bars.ImportBreadth
                                    }
                            }

                        let fired =
                            analyzeWith
                                (withThresholds
                                    {|
                                        SiblingOpen = 5
                                        ImportBreadth = 10
                                    |})
                                input
                            |> _.Violations

                        let relaxed =
                            analyzeWith
                                (withThresholds
                                    {|
                                        SiblingOpen = 8
                                        ImportBreadth = 10
                                    |})
                                input
                            |> _.Violations
                        // raising both thresholds above the fixture's 7 siblings and 12 distinct modules suppresses every import signal.
                        let quiet =
                            analyzeWith
                                (withThresholds
                                    {|
                                        SiblingOpen = 8
                                        ImportBreadth = 13
                                    |})
                                input
                            |> _.Violations

                        assertThat (hitsWithMessage [ "Import scope sprawl" ] fired |> List.length > 0) isTrue
                        // raising the sibling threshold above the fixture's 7 siblings suppresses the sibling message; a count-based import-sprawl remains because the file still spans >10 modules.
                        assertThat (hitsWithMessage [ "Import scope sprawl" ] relaxed |> List.length) (isEqualTo 0)
                        assertThat (hitsWithMessage [ "Import sprawl" ] relaxed |> List.length > 0) isTrue
                        // with both thresholds raised past the fixture's 7 siblings and 12 modules, no import signal fires at all.
                        assertThat (coherenceHits quiet |> List.length) (isEqualTo 0)
                    }
                )
        )

    // A project that caps runtime imports in its own lint can leave `import type` statements out of both
    // import signals, but an import whose specifiers are each marked `type` still loads its module and keeps counting.
    let typeOnlyImportsCanBeExcluded =
        let findings (countTypeOnly: bool) (fixture: string) =
            task {
                let! (sourceCode, tree) = parseFixture TypeScript.typeScriptLanguageAdapter fixture

                let input =
                    {
                        Source = sourceCode
                        Tree = tree
                        Language = TypeScript.typeScriptLanguageAdapter
                        FileName = "index.ts"
                    }

                let options =
                    { defaultThresholds with
                        Coherence =
                            { defaultThresholds.Coherence with
                                CountTypeOnlyImports = countTypeOnly
                            }
                    }

                return analyzeWith options input |> _.Violations
            }

        testAsync (
            "TypeScript: countTypeOnlyImports false leaves import type statements out of sprawl and fan-out",
            fun _ ->
                toAsync (
                    task {
                        let sprawl = hitsWithMessage [ "Import sprawl" ]
                        let fanOut = hitsWithMessage [ "Import member fan-out" ]
                        let! typeOnly = findings false "typescript/coherence/typeOnly/index.ts"
                        let! requireDefault = findings true "typescript/coherence/typeOnlyRequire/index.ts"
                        let! requireOff = findings false "typescript/coherence/typeOnlyRequire/index.ts"
                        let! fanOutDefault = findings true "typescript/coherence/typeOnlyFanOut/index.ts"
                        let! fanOutOff = findings false "typescript/coherence/typeOnlyFanOut/index.ts"

                        let! inlineSpecifiers =
                            findings false "typescript/coherence/inlineTypeSpecifiers/index.ts"

                        assertThat (sprawl typeOnly).IsEmpty isTrue
                        assertThat (sprawl requireDefault).IsEmpty isFalse
                        assertThat (sprawl requireOff).IsEmpty isTrue
                        assertThat (fanOut fanOutDefault).IsEmpty isFalse
                        assertThat (fanOut fanOutOff).IsEmpty isTrue
                        assertThat (sprawl inlineSpecifiers).IsEmpty isFalse
                    }
                )
        )

    let functionCountThresholdIsConfigurable =
        testAsync (
            "F#: configured function-count threshold controls the sprawl finding",
            fun _ ->
                toAsync (
                    task {
                        let! (sourceCode, tree) =
                            parseFixture FSharp.fSharpLanguageAdapter "fsharp/coherence/EntropyDump.fs"

                        let input =
                            {
                                Source = sourceCode
                                Tree = tree
                                Language = FSharp.fSharpLanguageAdapter
                                FileName = "EntropyDump.fs"
                            }

                        // decision: raise the generic function-count bar above the fixture's 13 functions and
                        // the sprawl finding disappears; leave it at the default of 12 and it fires — proving
                        // the configured value flows into the detector, not just through Config's merge.
                        /// Replace only the generic function-count threshold for this boundary
                        /// assertion.
                        let withGeneric (genericFunctionCount: int) =
                            { defaultThresholds with
                                Coherence =
                                    { defaultThresholds.Coherence with
                                        GenericFunctionCount = genericFunctionCount
                                    }
                            }

                        let fired = analyzeWith (withGeneric 12) input |> _.Violations
                        let relaxed = analyzeWith (withGeneric 14) input |> _.Violations

                        assertThat (hitsWithMessage [ "unrelated types" ] fired |> List.length > 0) isTrue
                        assertThat (coherenceHits relaxed |> List.length) (isEqualTo 0)
                    }
                )
        )

    let methodCountThresholdIsConfigurable =
        testAsync (
            "Python: configured god-class method-count bar controls the finding",
            fun _ ->
                toAsync (
                    task {
                        let! (sourceCode, tree) =
                            parseFixture Python.pythonLanguageAdapter "python/coherence/god_class.py"

                        let input =
                            {
                                Source = sourceCode
                                Tree = tree
                                Language = Python.pythonLanguageAdapter
                                FileName = "god_class.py"
                            }

                        // decision: the fixture has 17 methods, so it fires at the default medium bar of 15 but clears
                        // that bar at 18. Assert on the god-class message specifically — this file also trips an
                        // unrelated "classes split into groups" coherence hit that persists regardless of the bar,
                        // so a total coherence count would not isolate what the configured value controls.
                        /// Replace only the medium method-count boundary for this class-diversity
                        /// assertion.
                        let withMedium (methodCountMedium: int) =
                            { defaultThresholds with
                                Coherence =
                                    { defaultThresholds.Coherence with
                                        MethodCountMedium = methodCountMedium
                                    }
                            }

                        let fired = analyzeWith (withMedium 15) input |> _.Violations
                        let relaxed = analyzeWith (withMedium 18) input |> _.Violations

                        assertThat (hitsWithMessage [ "methods spanning" ] fired |> List.length > 0) isTrue
                        assertThat (hitsWithMessage [ "methods spanning" ] relaxed |> List.length) (isEqualTo 0)
                    }
                )
        )

    let godClassBoundaryAndStaticMethods =
        [
            "a class at the medium method-count bar stays quiet", "god_class_at_medium"
            "an all-static class stays quiet", "static_god_class"
        ]
        |> List.map (fun (name, fixture) ->
            buildTest
                "Python"
                Python.pythonLanguageAdapter
                "py"
                {
                    Name = name
                    Files = Map.ofList [ "py", fixture ]
                    Assert = assertGodClassQuiet
                })

    let typeScriptStaticGodClass =
        buildTest
            "TypeScript"
            TypeScript.typeScriptLanguageAdapter
            "ts"
            {
                Name = "an all-static class stays quiet"
                Files = Map.ofList [ "ts", "staticGodClass" ]
                Assert = assertGodClassQuiet
            }

    let kotlinMemberFanOut =
        buildTest
            "Kotlin"
            Kotlin.kotlinLanguageAdapter
            "kt"
            {
                Name = "many imported members from one package are flagged"
                Files =
                    Map.ofList
                        [
                            "py", "member_fan_out"
                            "ts", "memberFanOut"
                            "fs", "MemberFanOut"
                            "kt", "MemberFanOut"
                            "cpp", "member_fan_out"
                        ]
                Assert = assertKotlinMemberImportFanOut
            }

    let memberFanOuts =
        [
            "Python", Python.pythonLanguageAdapter, "py"
            "TypeScript", TypeScript.typeScriptLanguageAdapter, "ts"
        ]
        |> List.map (fun (label, language, extension) ->
            buildTest
                label
                language
                extension
                {
                    Name = "many imported members from one module are flagged"
                    Files =
                        Map.ofList
                            [
                                "py", "member_fan_out"
                                "ts", "memberFanOut"
                                "fs", "MemberFanOut"
                                "kt", "MemberFanOut"
                                "cpp", "member_fan_out"
                            ]
                    Assert = assertMemberImportFanOut
                })

    let pythonWildcardImport =
        buildTest
            "Python"
            Python.pythonLanguageAdapter
            "py"
            {
                Name = "wildcard imports warn about scope pollution"
                Files =
                    Map.ofList
                        [
                            "py", "wildcard_import"
                            "ts", "wildcardImport"
                            "fs", "WildcardImport"
                            "kt", "WildcardImport"
                            "cpp", "wildcard_import"
                        ]
                Assert = assertWildcardImportScopePollution
            }

    testList (
        "Integration: file coherence (real code examples)",
        block1
        @ block2
        @ block3
        @ [
            fSharpScopeSprawl
            siblingThresholdIsConfigurable
            typeOnlyImportsCanBeExcluded
            functionCountThresholdIsConfigurable
            methodCountThresholdIsConfigurable
            kotlinMemberFanOut
            pythonWildcardImport
            typeScriptStaticGodClass
            rustTestFunctionCount
        ]
        @ godClassBoundaryAndStaticMethods
        @ memberFanOuts
        @ docCommentBoundaryTests
        @ boundCallableTests
        @ staticBoundCallableTests
        @ reExportTests
        @ countedOnceTests
        @ [
            importAnchorTest
            nestedClassTest
            productionCopyOfTestFile
            standardLibraryTest
        ]
        @ nestedModuleTests
        @ rustModuleTests
        @ evidenceTests
        @ [ unmeasuredCountStaysMedium ]
    )
