// # DetectorFixtureMatrixTests
//
// This catalogue defines named positive, negative, and limitation scenarios for detectors across supported
// languages. Rows select real fixtures and expected rule/severity outcomes; TestUtils.detectorParityTests
// runs the complete registered pipeline and checks each named region. Grammar-specific edge cases and
// configurable boundaries remain in their dedicated suites.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DetectorFixtureMatrixTests

open Scriptorium.Quill
open type Scriptorium.Quill.Test

open Energy.Core.Violation
open Energy.Languages
open Energy.Tests.TestUtils

/// Build one language fixture case with its path and named expected outcomes.
let private fixture languageLabel language fixture expectations =
    {
        LanguageLabel = languageLabel
        Language = language
        Fixture = fixture
        Expectations = expectations
    }

/// Uppercase a nonempty scenario name's first character to match C# fixture naming while preserving the
/// remaining text.
let private cSharpFunctionName (name: FunctionName) =
    let (FunctionName text) = name
    FunctionName(System.Char.ToUpperInvariant(text.[0]).ToString() + text.Substring(1))

/// Adapt scenario names to C# capitalization, retaining clean/finding expectations and optional severity;
/// other languages keep the supplied names.
let private expectationsFor
    (language: Energy.Core.LanguageAdapter.LanguageAdapter)
    (expectations: FixtureExpectation list)
    =
    if language.Id = "csharp" then
        expectations
        |> List.map (function
            | StaysClean name -> StaysClean(cSharpFunctionName name)
            | ProducesFinding(name, severity) -> ProducesFinding(cSharpFunctionName name, severity))
    else
        expectations

/// Language-specific fixture names relative to each language's fixture folder, with TypeScript also
/// supplying the TSX grammar case.
type private FixturePaths =
    {
        Python: string
        TypeScript: string
        FSharp: string
        Kotlin: string
        CPlusPlus: string
        CSharp: string
    }

/// Build the shared Python, TypeScript, TSX, F#, Kotlin, C++, and C# rows with empty expectations,
/// prefixing each fixture name with its language folder; Erlang and Rust cases are supplied separately
/// where applicable.
let private allLanguages (paths: FixturePaths) =
    [
        fixture "Python" Python.pythonLanguageAdapter ("python/" + paths.Python) []
        fixture "TypeScript" TypeScript.typeScriptLanguageAdapter ("typescript/" + paths.TypeScript) []
        fixture "TSX" TypeScript.tsxLanguageAdapter ("typescript/" + paths.TypeScript) []
        fixture "F#" FSharp.fSharpLanguageAdapter ("fsharp/" + paths.FSharp) []
        fixture "Kotlin" Kotlin.kotlinLanguageAdapter ("kotlin/" + paths.Kotlin) []
        fixture "C++" CPlusPlus.cPlusPlusLanguageAdapter ("cpp/" + paths.CPlusPlus) []
        fixture "C#" CSharp.cSharpLanguageAdapter ("csharp/" + paths.CSharp) []
    ]

/// Attach the common expectations to every shared language row, adapting C# names.
let private commonCases (paths: FixturePaths) expectations =
    allLanguages paths
    |> List.map (fun item ->
        { item with
            Expectations = expectationsFor item.Language expectations
        })

/// Exercise named positive and negative detector scenarios through the registered pipeline.
///
/// decision: keeps the cross-language detector contract in one compact, source-oriented catalogue.
/// A reviewer can read each named function in the fixture beside its positive or negative outcome.
/// invariant: a detector added to the product has either a parity row here or an explicitly
/// language-specific regression test explaining why a shared example is not meaningful.
let tests =
    let parseDontValidate =
        commonCases
            {
                Python = "parse_dont_validate.py"
                TypeScript = "parseDontValidate.ts"
                FSharp = "ParseDontValidate.fs"
                Kotlin = "parseDontValidate.kt"
                CPlusPlus = "parse_dont_validate.cpp"
                CSharp = "ParseDontValidate.cs"
            }
            [
                ProducesFinding(FunctionName "flaggedPositive", Some Low)
                ProducesFinding(FunctionName "flaggedUpperBound", Some Low)
                StaysClean(FunctionName "cleanConstructed")
                StaysClean(FunctionName "cleanTransformed")
                StaysClean(FunctionName "cleanIdentity")
                StaysClean(FunctionName "cleanOtherInput")
                StaysClean(FunctionName "cleanNestedThrow")
                StaysClean(FunctionName "cleanInterveningWork")
                ProducesFinding(FunctionName "flaggedNonEmpty", Some Low)
                StaysClean(FunctionName "cleanNull")
                ProducesFinding(FunctionName "flaggedDispatch", Some Low)
                ProducesFinding(FunctionName "flaggedCheckOnly", Some Low)
                ProducesFinding(FunctionName "flaggedExplicitEmpty", Some Low)
                ProducesFinding(FunctionName "flaggedBareReturn", Some Low)
                StaysClean(FunctionName "cleanGuardThenWork")
                StaysClean(FunctionName "cleanNoCheck")
                StaysClean(FunctionName "cleanConditionalThrow")
                StaysClean(FunctionName "cleanUnconditionalThrow")
                ProducesFinding(FunctionName "flaggedBooleanValidator", Some Low)
                ProducesFinding(FunctionName "flaggedThrowingBoolean", Some Low)
                ProducesFinding(FunctionName "flaggedNullBooleanValidator", Some Low)
                StaysClean(FunctionName "cleanBooleanQuery")
                StaysClean(FunctionName "cleanExplicitNarrowingValidator")
                // A truthy literal from the guard branch is not a rejection in any language, so
                // flipped validators never extract.
                StaysClean(FunctionName "cleanFlipped")
            ]
        |> List.map (fun item ->
            if item.Language.Id = "typescript" || item.Language.Id = "typescriptreact" then
                { item with
                    Expectations =
                        item.Expectations
                        @ [
                            StaysClean(FunctionName "cleanRefined")
                            StaysClean(FunctionName "cleanUntyped")
                            StaysClean(FunctionName "cleanCommentOnly")
                            StaysClean(FunctionName "cleanAssertion")
                            StaysClean(FunctionName "constructor(readonly")
                            ProducesFinding(FunctionName "flaggedOpaqueNullCheck", Some Low)
                            ProducesFinding(FunctionName "flaggedOpaqueNullArgument", Some Low)
                            ProducesFinding(FunctionName "flaggedUntypedCheck", Some Low)
                        ]
                }
            elif item.Language.Id = "python" then
                // Python-only: a leading docstring is non-executable documentation and must not
                // break the guard shape; the other languages document with comments, already discarded.
                // The inverted null comparison flags like its None polarity (direction independence).
                { item with
                    Expectations =
                        item.Expectations
                        @ [
                            ProducesFinding(FunctionName "flaggedDocstring", Some Low)
                            ProducesFinding(FunctionName "flaggedInvertedNullBooleanValidator", Some Low)
                        ]
                }
            elif item.Language.Id = "fsharp" then
                // F#-only: the printf-style failure variants must reject like their unformatted
                // bases. F# has no narrowing-contract construct a signature can carry (no type
                // predicates, no contracts), so its cleanExplicitNarrowingValidator fixture is a
                // plain boolean null validator and remains a finding (limitation case). The inverted
                // null comparison flags like its null polarity (direction independence); a throwing
                // then branch is not an extracted rejection.
                { item with
                    Expectations =
                        (item.Expectations
                         |> List.map (function
                             | StaysClean(FunctionName "cleanExplicitNarrowingValidator") ->
                                 ProducesFinding(FunctionName "cleanExplicitNarrowingValidator", Some Low)
                             | other -> other))
                        @ [
                            ProducesFinding(FunctionName "flaggedFailWithFormat", Some Low)
                            ProducesFinding(FunctionName "flaggedInvalidArgFormat", Some Low)
                            ProducesFinding(FunctionName "flaggedInvertedNullBooleanValidator", Some Low)
                            StaysClean(FunctionName "cleanThrowingThen")
                        ]
                }
            elif item.Language.Id = "kotlin" then
                // Kotlin-only: nullable parameters whose identity returns discard a non-empty
                // guarantee are findings, whether the guard is a call or explicit check. An
                // expression-form if (no return statements) extracts like block form.
                { item with
                    Expectations =
                        item.Expectations
                        @ [
                            ProducesFinding(FunctionName "cleanNullable", Some Low)
                            ProducesFinding(FunctionName "flaggedNullable", Some Low)
                            ProducesFinding(FunctionName "flaggedExpressionIf", Some Low)
                        ]
                }
            elif item.Language.Id = "csharp" then
                { item with
                    Expectations =
                        item.Expectations
                        @ [
                            ProducesFinding(FunctionName "CleanNullCheck", Some Low)
                            ProducesFinding(FunctionName "FlaggedUnrelatedNarrowingValidator", Some Low)
                            StaysClean(FunctionName "public CheckedAmount")
                        ]
                }
            elif item.Language.Id = "cpp" then
                // C++ has no standard narrowing annotation a signature can carry, so its
                // cleanExplicitNarrowingValidator fixture is a plain boolean null validator and
                // remains a finding (limitation case).
                { item with
                    Expectations =
                        (item.Expectations
                         |> List.map (function
                             | StaysClean(FunctionName "cleanExplicitNarrowingValidator") ->
                                 ProducesFinding(FunctionName "cleanExplicitNarrowingValidator", Some Low)
                             | other -> other))
                }
            else
                item)
        // Erlang's explicit rejecting case and if clauses expose a local validator contract.
        // Function-head guards and cross-clause validation remain outside this row.
        |> fun cases ->
            cases
            @ [
                fixture
                    "Erlang"
                    Erlang.erlangLanguageAdapter
                    "erlang/ParseDontValidate.erl"
                    [
                        ProducesFinding(FunctionName "flagged_empty_case", Some Low)
                        ProducesFinding(FunctionName "flagged_positive_if", Some Low)
                        ProducesFinding(FunctionName "flagged_predicate_case", Some Low)
                        ProducesFinding(FunctionName "flagged_error_two_args", Some Low)
                        ProducesFinding(FunctionName "flagged_boolean_success", Some Low)
                        ProducesFinding(FunctionName "flagged_rejection_comment", Some Low)
                        ProducesFinding(FunctionName "flagged_success_comment", Some Low)
                        ProducesFinding(FunctionName "flagged_throw_argument_comment", Some Low)
                        ProducesFinding(FunctionName "flagged_if_comments", Some Low)
                        ProducesFinding(FunctionName "flagged_function_body_comment", Some Low)
                        StaysClean(FunctionName "clean_constructed")
                        StaysClean(FunctionName "clean_transformed")
                        StaysClean(FunctionName "clean_boolean_query")
                        StaysClean(FunctionName "clean_if_query")
                        StaysClean(FunctionName "clean_other_input")
                        StaysClean(FunctionName "clean_intervening_work")
                        StaysClean(FunctionName "clean_commented_intervening_work")
                        StaysClean(FunctionName "clean_exit_signal")
                        StaysClean(FunctionName "clean_other_module")
                        StaysClean(FunctionName "clean_head_guard")
                        StaysClean(FunctionName "clean_cross_clause")
                    ]
            ]

    let magicNumbers =
        commonCases
            {
                Python = "magic_number.py"
                TypeScript = "magicNumber.ts"
                FSharp = "MagicNumber.fs"
                Kotlin = "MagicNumber.kt"
                CPlusPlus = "magic_number.cpp"
                CSharp = "MagicNumber.cs"
            }
            [
                StaysClean(FunctionName "cleanCommonValues")
                StaysClean(FunctionName "cleanNegativeValue")
                ProducesFinding(FunctionName "flaggedMagicNumbers", None)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/Adapter.erl"
                [
                    StaysClean(FunctionName "clean_values")
                    ProducesFinding(FunctionName "flagged_magic", Some Low)
                ]
        ]

    let magicStrings =
        commonCases
            {
                Python = "magic_string.py"
                TypeScript = "magicString.ts"
                FSharp = "MagicString.fs"
                Kotlin = "MagicString.kt"
                CPlusPlus = "magic_string.cpp"
                CSharp = "MagicString.cs"
            }
            [
                StaysClean(FunctionName "cleanValues")
                StaysClean(FunctionName "cleanCaseResult")
                ProducesFinding(FunctionName "flaggedMagicString", None)
                ProducesFinding(FunctionName "flaggedInequality", Some Low)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [
                    StaysClean(FunctionName "clean_strings")
                    ProducesFinding(FunctionName "flagged_strings", Some Low)
                ]
        ]

    // Case-pattern and inequality decision points: a string repeated as a match/switch case pattern or
    // inequality operand is flagged, while arm results stay clean. C++ is the case-pattern limitation row:
    // its switch labels cannot be strings, so the common cleanCaseResult scenario above is its only case
    // coverage. Erlang and Rust inequality rows live here because their fixtures are dedicated files.
    let magicStringDecisionPoints =
        let flagged = [ ProducesFinding(FunctionName "flaggedCasePattern", Some Low) ]

        // `.get("key")` lookups are modeled where that call is the idiomatic map lookup; F#, C++, and C#
        // look keys up through Map functions, at(), or indexers, stated as clean limitation scenarios.
        let keyLookups =
            flagged
            @ [
                ProducesFinding(FunctionName "flaggedGetKey", Some Low)
                StaysClean(FunctionName "cleanGetNonKey")
            ]

        // Optional chaining and a non-null assertion leave the callee a member access named `get`.
        let optionalKeyLookup =
            [ ProducesFinding(FunctionName "flaggedOptionalGetKey", Some Low) ]

        let keyLookupLimitation =
            flagged @ [ StaysClean(FunctionName "cleanKeyLookupLimitation") ]

        [
            fixture "Python" Python.pythonLanguageAdapter "python/magic_string.py" keyLookups
            fixture
                "TypeScript"
                TypeScript.typeScriptLanguageAdapter
                "typescript/magicString.ts"
                (keyLookups @ optionalKeyLookup)
            fixture "TSX" TypeScript.tsxLanguageAdapter "typescript/magicString.ts" (keyLookups @ optionalKeyLookup)
            fixture "F#" FSharp.fSharpLanguageAdapter "fsharp/MagicString.fs" keyLookupLimitation
            fixture
                "Kotlin"
                Kotlin.kotlinLanguageAdapter
                "kotlin/MagicString.kt"
                (keyLookups @ [ ProducesFinding(FunctionName "flaggedSafeGetKey", Some Low) ])
            fixture
                "C++"
                CPlusPlus.cPlusPlusLanguageAdapter
                "cpp/magic_string.cpp"
                [ StaysClean(FunctionName "cleanKeyLookupLimitation") ]
            fixture
                "C#"
                CSharp.cSharpLanguageAdapter
                "csharp/MagicString.cs"
                (expectationsFor CSharp.cSharpLanguageAdapter keyLookupLimitation)
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/MagicString.erl"
                [
                    ProducesFinding(FunctionName "flagged_case_pattern", Some Low)
                    StaysClean(FunctionName "clean_case_result")
                    ProducesFinding(FunctionName "flagged_inequality", Some Low)
                ]
            fixture
                "Rust"
                Rust.rustLanguageAdapter
                "rust/magic_string.rs"
                [
                    ProducesFinding(FunctionName "flagged_case_pattern", Some Low)
                    StaysClean(FunctionName "clean_case_result")
                    StaysClean(FunctionName "clean_guard_body")
                    ProducesFinding(FunctionName "flagged_if_let", Some Low)
                    ProducesFinding(FunctionName "flagged_wrapped_equality", Some Low)
                    StaysClean(FunctionName "clean_call_argument")
                    ProducesFinding(FunctionName "flagged_macro_pattern", Some Low)
                    ProducesFinding(FunctionName "flagged_nested_macro_pattern", Some Low)
                    // A `matches!` guard is an unparsed token tree, so its comparison is not a decision
                    // point; other macros' arguments are never interpreted.
                    StaysClean(FunctionName "clean_macro_guard")
                    StaysClean(FunctionName "clean_other_macro")
                    ProducesFinding(FunctionName "flagged_inequality", Some Low)
                    ProducesFinding(FunctionName "flagged_get_key", Some Low)
                    StaysClean(FunctionName "clean_get_non_key")
                    StaysClean(FunctionName "clean_get_reference_limitation")
                ]
        ]

    let nesting =
        commonCases
            {
                Python = "nesting.py"
                TypeScript = "nesting.ts"
                FSharp = "Nesting.fs"
                Kotlin = "Nesting.kt"
                CPlusPlus = "nesting.cpp"
                CSharp = "Nesting.cs"
            }
            [
                StaysClean(FunctionName "cleanShallowNesting")
                ProducesFinding(FunctionName "flaggedDeepNesting", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereNesting", Some High)
                ProducesFinding(FunctionName "flaggedTryNesting", None)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [
                    StaysClean(FunctionName "clean_branching")
                    ProducesFinding(FunctionName "deep_nesting", Some Medium)
                ]
        ]

    let cyclomatic =
        commonCases
            {
                Python = "cyclomatic_complexity.py"
                TypeScript = "cyclomaticComplexity.ts"
                FSharp = "CyclomaticComplexity.fs"
                Kotlin = "CyclomaticComplexity.kt"
                CPlusPlus = "cyclomatic_complexity.cpp"
                CSharp = "CyclomaticComplexity.cs"
            }
            [
                StaysClean(FunctionName "cleanSimpleFunction")
                ProducesFinding(FunctionName "flaggedComplexFunction", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereFunction", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [
                    StaysClean(FunctionName "clean_branching")
                    ProducesFinding(FunctionName "flagged_branching", Some Medium)
                ]
        ]

    let cognitive =
        commonCases
            {
                Python = "cognitive_complexity.py"
                TypeScript = "cognitiveComplexity.ts"
                FSharp = "CognitiveComplexity.fs"
                Kotlin = "CognitiveComplexity.kt"
                CPlusPlus = "cognitive_complexity.cpp"
                CSharp = "CognitiveComplexity.cs"
            }
            [
                StaysClean(FunctionName "cleanSimpleFunction")
                ProducesFinding(FunctionName "flaggedComplexFunction", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereFunction", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [
                    StaysClean(FunctionName "clean_branching")
                    ProducesFinding(FunctionName "deep_nesting", Some Medium)
                ]
        ]

    let parameters =
        commonCases
            {
                Python = "parameter_count.py"
                TypeScript = "parameterCount.ts"
                FSharp = "ParameterCount.fs"
                Kotlin = "ParameterCount.kt"
                CPlusPlus = "parameter_count.cpp"
                CSharp = "ParameterCount.cs"
            }
            [
                StaysClean(FunctionName "cleanFewParams")
                ProducesFinding(FunctionName "flaggedManyParams", Some Medium)
                ProducesFinding(FunctionName "flaggedTooManyParams", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/Adapter.erl"
                [
                    StaysClean(FunctionName "clean_values")
                    ProducesFinding(FunctionName "flagged_parameters", Some Medium)
                ]
        ]

    let anonymousCallablePaths =
        {
            Python = "anonymous_callable_analysis.py"
            TypeScript = "anonymousCallableAnalysis.ts"
            FSharp = "AnonymousCallableAnalysis.fs"
            Kotlin = "AnonymousCallableAnalysis.kt"
            CPlusPlus = "anonymous_callable_analysis.cpp"
            CSharp = "AnonymousCallableAnalysis.cs"
        }

    let anonymousCyclomatic =
        commonCases
            anonymousCallablePaths
            [
                StaysClean(FunctionName "cleanAnonymousCallable")
                ProducesFinding(FunctionName "flaggedAnonymousCyclomatic", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereAnonymousCyclomatic", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/Anonymous.erl"
                [
                    StaysClean(FunctionName "clean_anon")
                    ProducesFinding(FunctionName "branchy_anon", Some Medium)
                ]
        ]

    let anonymousCognitive =
        commonCases
            anonymousCallablePaths
            [
                StaysClean(FunctionName "cleanAnonymousCallable")
                ProducesFinding(FunctionName "flaggedAnonymousCognitive", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereAnonymousCognitive", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/Anonymous.erl"
                [
                    StaysClean(FunctionName "clean_anon")
                    ProducesFinding(FunctionName "deep_anon", None)
                ]
        ]

    let anonymousParameters =
        commonCases
            anonymousCallablePaths
            [
                StaysClean(FunctionName "cleanAnonymousCallable")
                ProducesFinding(FunctionName "flaggedAnonymousParameters", Some Medium)
                ProducesFinding(FunctionName "flaggedSevereAnonymousParameters", Some High)
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/Anonymous.erl"
                [
                    StaysClean(FunctionName "clean_anon")
                    ProducesFinding(FunctionName "many_args", Some Medium)
                ]
        ]

    let primitiveObsession =
        commonCases
            {
                Python = "primitive_obsession.py"
                TypeScript = "primitiveObsession.ts"
                FSharp = "PrimitiveObsession.fs"
                Kotlin = "PrimitiveObsession.kt"
                CPlusPlus = "primitive_obsession.cpp"
                CSharp = "PrimitiveObsession.cs"
            }
            [
                StaysClean(FunctionName "cleanDistinctTypes")
                StaysClean(FunctionName "cleanInequalityChecks")
                ProducesFinding(FunctionName "flaggedSwapRisk", None)
                ProducesFinding(FunctionName "flaggedStringlyTyped", None)
            ]
        @ [
            fixture
                "Erlang (string dispatch; no static parameter types)"
                Erlang.erlangLanguageAdapter
                "erlang/Primitive.erl"
                [
                    StaysClean(FunctionName "clean_dispatch")
                    StaysClean(FunctionName "clean_inequality")
                    ProducesFinding(FunctionName "flagged_dispatch", Some Low)
                ]
        ]

    let flagArgument =
        commonCases
            {
                Python = "flag_argument.py"
                TypeScript = "flagArgument.ts"
                FSharp = "FlagArgument.fs"
                Kotlin = "FlagArgument.kt"
                CPlusPlus = "flag_argument.cpp"
                CSharp = "FlagArgument.cs"
            }
            [
                ProducesFinding(FunctionName "flaggedFlagArgument", Some Low)
                ProducesFinding(FunctionName "flaggedNegatedFlag", Some Low)
                ProducesFinding(FunctionName "flaggedConditionalExpressionFlag", Some Low)
                StaysClean(FunctionName "cleanStoredBoolean")
                StaysClean(FunctionName "cleanForwardedBoolean")
            ]
        @ [
            fixture
                "Python (keyword-only flag)"
                Python.pythonLanguageAdapter
                "python/flag_argument.py"
                [ StaysClean(FunctionName "cleanKeywordOnlyFlag") ]
            fixture
                "Rust"
                Rust.rustLanguageAdapter
                "rust/flag_argument.rs"
                [
                    ProducesFinding(FunctionName "flagged_flag_argument", Some Low)
                    ProducesFinding(FunctionName "flagged_negated_flag", Some Low)
                    StaysClean(FunctionName "clean_stored_boolean")
                    StaysClean(FunctionName "clean_forwarded_boolean")
                ]
        ]

    let opaqueBoolean =
        allLanguages
            {
                Python = "opaque_boolean.py"
                TypeScript = "opaqueBoolean.ts"
                FSharp = "OpaqueBoolean.fs"
                Kotlin = "OpaqueBoolean.kt"
                CPlusPlus = "opaque_boolean.cpp"
                CSharp = "OpaqueBoolean.cs"
            }
        |> List.map (fun item ->
            let labeledScenario =
                match item.Language.Id with
                | "python" -> "suppressedKeywordArgument"
                | "typescript"
                | "typescriptreact" -> "suppressedObjectLiteralField"
                | "fsharp"
                | "kotlin" -> "suppressedNamedArgument"
                | "cpp" -> "suppressedLabeledAggregateField"
                | "csharp" -> "suppressedNamedArgument"
                | _ -> "suppressedNonCallUsage"

            { item with
                Expectations =
                    [
                        StaysClean(FunctionName "cleanSoleBoolean")
                        ProducesFinding(FunctionName "flaggedPositionalBooleanAmongOthers", None)
                        ProducesFinding(FunctionName "flaggedAssertionBoolean", Some Low)
                        StaysClean(FunctionName labeledScenario)
                        StaysClean(FunctionName "suppressedNonCallUsage")
                    ]
            })
        |> List.map (fun item ->
            { item with
                Expectations = expectationsFor item.Language item.Expectations
            })
        |> fun cases ->
            cases
            @ [
                fixture
                    "Erlang"
                    Erlang.erlangLanguageAdapter
                    "erlang/Adapter.erl"
                    [
                        StaysClean(FunctionName "clean_values")
                        ProducesFinding(FunctionName "flagged_boolean", Some Low)
                    ]
            ]

    let logicalControlFlow =
        [
            fixture
                "Python"
                Python.pythonLanguageAdapter
                "python/logical_control_flow.py"
                [
                    StaysClean(FunctionName "cleanExplicitIf")
                    ProducesFinding(FunctionName "flaggedAndAsIf", Some Low)
                    ProducesFinding(FunctionName "flaggedOrAsUnless", Some Low)
                ]
            fixture
                "TypeScript"
                TypeScript.typeScriptLanguageAdapter
                "typescript/logicalControlFlow.ts"
                [
                    StaysClean(FunctionName "cleanExplicitIf")
                    ProducesFinding(FunctionName "flaggedAndAsIf", Some Low)
                    ProducesFinding(FunctionName "flaggedOrAsUnless", Some Low)
                ]
            fixture
                "C++"
                CPlusPlus.cPlusPlusLanguageAdapter
                "cpp/logical_control_flow.cpp"
                [
                    StaysClean(FunctionName "cleanExplicitIf")
                    ProducesFinding(FunctionName "flaggedAndAsIf", Some Low)
                    ProducesFinding(FunctionName "flaggedOrAsUnless", Some Low)
                ]
            // C# rejects bare `condition && action()` and `condition || action()` expressions as
            // statements, so the source-level shorthand this detector recognizes is unavailable.
            fixture
                "C#"
                CSharp.cSharpLanguageAdapter
                "csharp/LogicalControlFlow.cs"
                [ StaysClean(FunctionName "CleanExplicitIf") ]
            // Erlang's clause body has expressions rather than statement wrappers; the current
            // detector's JS-style shorthand does not describe this syntax.
            fixture
                "Erlang (statement-form limitation)"
                Erlang.erlangLanguageAdapter
                "erlang/Primitive.erl"
                [ StaysClean(FunctionName "flagged_dispatch") ]
        ]

    let matchOpportunity =
        commonCases
            {
                Python = "match_opportunity.py"
                TypeScript = "matchOpportunity.ts"
                FSharp = "MatchOpportunity.fs"
                Kotlin = "MatchOpportunity.kt"
                CPlusPlus = "match_opportunity.cpp"
                CSharp = "MatchOpportunity.cs"
            }
            [
                StaysClean(FunctionName "cleanMixedConditions")
                StaysClean(FunctionName "cleanInequalityChain")
                ProducesFinding(FunctionName "flaggedThreeWayChain", None)
            ]
        // Erlang dispatches through `case` or guarded `if` clauses, not an if/elif chain.
        @ [
            fixture
                "Erlang (clause-dispatch limitation)"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [ StaysClean(FunctionName "clean_branching") ]
        ]

    // F# has no equivalent block-shaped conditional in its grammar, so its fixture makes the
    // supported-language boundary visible as a clean case rather than pretending it is parity.
    let inversion =
        [
            fixture
                "Python"
                Python.pythonLanguageAdapter
                "python/inversion.py"
                [
                    StaysClean(FunctionName "cleanEarlyReturn")
                    ProducesFinding(FunctionName "flaggedDominantIf", None)
                    ProducesFinding(FunctionName "flaggedValidationChain", None)
                ]
            fixture
                "TypeScript"
                TypeScript.typeScriptLanguageAdapter
                "typescript/inversion.ts"
                [
                    StaysClean(FunctionName "cleanEarlyReturn")
                    ProducesFinding(FunctionName "flaggedDominantIf", None)
                    ProducesFinding(FunctionName "flaggedValidationChain", None)
                ]
            fixture
                "Kotlin"
                Kotlin.kotlinLanguageAdapter
                "kotlin/Inversion.kt"
                [
                    StaysClean(FunctionName "cleanEarlyReturn")
                    ProducesFinding(FunctionName "flaggedDominantIf", None)
                    ProducesFinding(FunctionName "flaggedValidationChain", None)
                ]
            fixture
                "C++"
                CPlusPlus.cPlusPlusLanguageAdapter
                "cpp/inversion.cpp"
                [
                    StaysClean(FunctionName "cleanEarlyReturn")
                    ProducesFinding(FunctionName "flaggedDominantIf", None)
                    ProducesFinding(FunctionName "flaggedValidationChain", None)
                ]
            fixture
                "F# (grammar limitation)"
                FSharp.fSharpLanguageAdapter
                "fsharp/Inversion.fs"
                [ StaysClean(FunctionName "unflaggedValidationChain") ]
            fixture
                "C#"
                CSharp.cSharpLanguageAdapter
                "csharp/Inversion.cs"
                [
                    StaysClean(FunctionName "CleanEarlyReturn")
                    ProducesFinding(FunctionName "FlaggedDominantIf", None)
                    ProducesFinding(FunctionName "FlaggedValidationChain", None)
                ]
            // Erlang `if` is a guard-clause dispatch, so the imperative guard-extraction rule
            // does not apply; nested cases remain visible to nesting/cognitive detectors.
            fixture
                "Erlang (guard-clause limitation)"
                Erlang.erlangLanguageAdapter
                "erlang/ControlFlow.erl"
                [ StaysClean(FunctionName "deep_nesting") ]
        ]

    // These scenarios distinguish terminal guard candidates from optional work and alternatives.
    let inversionFeedback =
        commonCases
            {
                Python = "inversion_feedback.py"
                TypeScript = "inversionFeedback.ts"
                FSharp = "Inversion.fs"
                Kotlin = "InversionFeedback.kt"
                CPlusPlus = "inversion_feedback.cpp"
                CSharp = "InversionFeedback.cs"
            }
            [
                StaysClean(FunctionName "cleanRequiredFollowup")
                StaysClean(FunctionName "cleanDominantFollowup")
                StaysClean(FunctionName "cleanInterveningWork")
                StaysClean(FunctionName "cleanAlternativeBranch")
                StaysClean(FunctionName "cleanFlatAlternatives")
                StaysClean(FunctionName "cleanTwoLevels")
                StaysClean(FunctionName "cleanCommentHeavyBlock")
                StaysClean(FunctionName "cleanNestedFunction")
                ProducesFinding(FunctionName "flaggedAlternativeBody", Some Medium)
                ProducesFinding(FunctionName "flaggedThreeLevels", Some Medium)
                ProducesFinding(FunctionName "flaggedFourLevels", Some Medium)
                ProducesFinding(FunctionName "flaggedFiveGuards", Some Medium)
                ProducesFinding(FunctionName "flaggedNestedElse", Some Medium)
                ProducesFinding(FunctionName "flaggedImplicitFallthrough", Some Medium)
            ]
        // The existing inversion matrix above explicitly asserts the F# grammar limitation.
        |> List.filter (fun fixtureCase -> fixtureCase.LanguageLabel <> "F#")
        |> List.map (fun item ->
            if item.Language.Id = "python" then
                item
            else
                { item with
                    Expectations =
                        item.Expectations
                        @ expectationsFor item.Language [ StaysClean(FunctionName "cleanUnbracedElse") ]
                })

    /// Build the shared error-boundary fixture rows with the supplied named expectations.
    let recoveryRules expectations =
        commonCases
            {
                Python = "recovery_rules.py"
                TypeScript = "recovery_rules.ts"
                FSharp = "RecoveryRules.fs"
                Kotlin = "RecoveryRules.kt"
                CPlusPlus = "recovery_rules.cpp"
                CSharp = "RecoveryRules.cs"
            }
            expectations

    let broadScope =
        recoveryRules
            [
                ProducesFinding(FunctionName "broadScope", Some High)
                StaysClean(FunctionName "twoLineProtected")
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ErrorBoundary.erl"
                [
                    StaysClean(FunctionName "clean_boundary")
                    ProducesFinding(FunctionName "broad_boundary", Some High)
                ]
        ]

    let recoveryDominance =
        recoveryRules
            [
                ProducesFinding(FunctionName "twoLineProtected", Some High)
                StaysClean(FunctionName "oneLineProtected")
                ProducesFinding(FunctionName "workBefore", Some Medium)
                ProducesFinding(FunctionName "workAfter", Some Medium)
                ProducesFinding(FunctionName "multilineLoop", Some High)
                StaysClean(FunctionName "commentedTrivial")
            ]
        @ [
            fixture
                "Erlang"
                Erlang.erlangLanguageAdapter
                "erlang/ErrorBoundary.erl"
                [
                    StaysClean(FunctionName "clean_boundary")
                    ProducesFinding(FunctionName "recovery_heavy", Some High)
                ]
        ]

    let oversizedRecovery =
        recoveryRules
            [
                StaysClean(FunctionName "atLimit")
                ProducesFinding(FunctionName "overLimit", Some Medium)
                StaysClean(FunctionName "commentedLimit")
                StaysClean(FunctionName "separateHandlers")
            ]
        |> List.map (fun item ->
            let name =
                if item.Language.Id = "csharp" then
                    "OversizedCleanup"
                else
                    "oversizedCleanup"

            { item with
                Expectations =
                    item.Expectations
                    @ [
                        if item.Language.Id = "cpp" then
                            StaysClean(FunctionName name)
                        else
                            ProducesFinding(FunctionName name, Some Medium)
                    ]
            })
        |> fun cases ->
            cases
            @ [
                fixture
                    "Erlang"
                    Erlang.erlangLanguageAdapter
                    "erlang/ErrorBoundary.erl"
                    [
                        StaysClean(FunctionName "clean_boundary")
                        ProducesFinding(FunctionName "oversized_recovery", Some Medium)
                    ]
            ]

    let errorShadowing =
        allLanguages
            {
                Python = "error_shadowing.py"
                TypeScript = "errorShadowing.ts"
                FSharp = "ErrorShadowing.fs"
                Kotlin = "errorShadowing.kt"
                CPlusPlus = "error_shadowing.cpp"
                CSharp = "ErrorShadowing.cs"
            }
        |> List.map (fun item ->
            { item with
                Expectations =
                    [
                        StaysClean(FunctionName "cleanPath")
                        StaysClean(FunctionName "shadowedByError")
                    ]
                    |> expectationsFor item.Language
            })
        |> List.append
            [
                fixture
                    "Python (recovery-dominated regression)"
                    Python.pythonLanguageAdapter
                    "python/error_shadowing_recovery_heavy.py"
                    [
                        StaysClean(FunctionName "recoveryDominates")
                        StaysClean(FunctionName "recoveryShadowsRealWork")
                    ]
                fixture
                    "Erlang"
                    Erlang.erlangLanguageAdapter
                    "erlang/ErrorBoundary.erl"
                    [
                        StaysClean(FunctionName "clean_boundary")
                        StaysClean(FunctionName "recovery_heavy")
                    ]
            ]

    /// Build the Rust adapter fixture case with its supplied expected outcomes.
    let rust expectations =
        fixture "Rust" Rust.rustLanguageAdapter "rust/adapter.rs" expectations

    testList (
        "Integration: detector fixture parity matrix",
        [
            yield! detectorParityTests "magic numbers" Magic magicNumbers
            yield!
                detectorParityTests
                    "Rust magic values"
                    Magic
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_magic", Some Low)
                                ProducesFinding(FunctionName "flagged_string", Some Low)
                                StaysClean(FunctionName "clean_string")
                            ]
                    ]
            yield!
                detectorParityTests
                    "Rust suffixed magic numbers"
                    Magic
                    [
                        fixture
                            "Rust"
                            Rust.rustLanguageAdapter
                            "rust/constants.rs"
                            [
                                ProducesFinding(FunctionName "flagged_u32", Some Low)
                                ProducesFinding(FunctionName "flagged_i32", Some Low)
                                ProducesFinding(FunctionName "flagged_f64", Some Low)
                                StaysClean(FunctionName "clean_allowlisted_suffix")
                            ]
                    ]
            yield! detectorParityTests "magic strings" Magic magicStrings
            yield! detectorParityTests "magic string decision points" Magic magicStringDecisionPoints
            yield! detectorParityTests "nesting" Nesting nesting
            yield!
                detectorParityTests
                    "Rust nesting"
                    Nesting
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_deep", Some Medium)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield! detectorParityTests "cyclomatic complexity" Complexity cyclomatic
            yield!
                detectorParityTests
                    "Rust cyclomatic complexity"
                    Complexity
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_complexity", Some Medium)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield! detectorParityTests "anonymous cyclomatic complexity" Complexity anonymousCyclomatic
            yield! detectorParityTests "cognitive complexity" Cognitive cognitive
            yield!
                detectorParityTests
                    "Rust cognitive complexity"
                    Cognitive
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_deep", Some Medium)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield! detectorParityTests "anonymous cognitive complexity" Cognitive anonymousCognitive
            // Exact-score parity includes straight-line, boolean, branch, loop, dispatch and closure
            // scenarios. Python/F# lack do-while syntax; C++ uses lambdas instead of local named functions.
            // F# has no early-return statement; its unit conditional is tested without claiming a guard exit.
            yield! CognitiveRuleTests.fixtureTests
            yield! detectorParityTests "parameter count" Parameters parameters
            yield!
                detectorParityTests
                    "Rust parameter count"
                    Parameters
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_parameters", Some Medium)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield!
                detectorParityTests
                    "Rust import coherence"
                    Coherence
                    [
                        fixture
                            "Rust"
                            Rust.rustLanguageAdapter
                            "rust/imports.rs"
                            [
                                ProducesFinding(FunctionName "flagged_wildcard", Some Medium)
                                StaysClean(FunctionName "clean_import")
                            ]
                    ]
            yield!
                detectorParityTests
                    "Rust explicit member fan-out"
                    Coherence
                    [
                        fixture
                            "Rust"
                            Rust.rustLanguageAdapter
                            "rust/explicit_imports.rs"
                            [ ProducesFinding(FunctionName "flagged_explicit_members", Some Medium) ]
                    ]
            yield! detectorParityTests "anonymous parameter count" Parameters anonymousParameters
            yield!
                detectorParityTests
                    "Rust closure parameter count"
                    Parameters
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "closure_owner", Some Medium)
                                ProducesFinding(FunctionName "untyped_closure_owner", Some Medium)
                            ]
                    ]
            yield! detectorParityTests "primitive obsession" PrimitiveObsession primitiveObsession
            yield! detectorParityTests "flag argument" PrimitiveObsession flagArgument
            yield!
                detectorParityTests
                    "Rust primitive obsession"
                    PrimitiveObsession
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_boolean", Some Medium)
                                StaysClean(FunctionName "flagged_magic")
                            ]
                    ]
            yield! detectorParityTests "parse, don't validate" ParseDontValidate parseDontValidate
            yield!
                detectorParityTests
                    "Rust parse-don't-validate"
                    ParseDontValidate
                    [
                        fixture
                            "Rust"
                            Rust.rustLanguageAdapter
                            "rust/parse_dont_validate.rs"
                            [
                                ProducesFinding(FunctionName "flagged_result_guard", Some Low)
                                ProducesFinding(FunctionName "flagged_option_guard", Some Low)
                                ProducesFinding(FunctionName "flagged_explicit_return", Some Low)
                                ProducesFinding(FunctionName "flagged_result_match", Some Low)
                                ProducesFinding(FunctionName "flagged_option_match", Some Low)
                                StaysClean(FunctionName "clean_constructed")
                                StaysClean(FunctionName "clean_option_constructed")
                                StaysClean(FunctionName "clean_transformed")
                                StaysClean(FunctionName "clean_other_input")
                                StaysClean(FunctionName "clean_unrelated_result")
                                StaysClean(FunctionName "clean_unrelated_option")
                                StaysClean(FunctionName "clean_intervening_work")
                                StaysClean(FunctionName "clean_nested_rejection")
                                StaysClean(FunctionName "clean_panic")
                                StaysClean(FunctionName "clean_guarded_match")
                                StaysClean(FunctionName "clean_guarded_literal_match")
                            ]
                    ]
            yield! detectorParityTests "opaque boolean" OpaqueBoolean opaqueBoolean
            yield!
                detectorParityTests
                    "Rust opaque boolean"
                    OpaqueBoolean
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_opaque", Some Low)
                                StaysClean(FunctionName "clean_sole_boolean")
                                StaysClean(FunctionName "clean_named_boolean")
                            ]
                    ]
            yield! detectorParityTests "logical control flow" LogicalControlFlow logicalControlFlow
            yield!
                detectorParityTests
                    "Rust logical control flow"
                    LogicalControlFlow
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_logical", Some Low)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield! detectorParityTests "match opportunity" MatchOpportunity matchOpportunity
            yield!
                detectorParityTests
                    "Rust match opportunity"
                    MatchOpportunity
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_match_opportunity", Some Low)
                                StaysClean(FunctionName "clean_match")
                            ]
                    ]
            yield! detectorParityTests "inversion" Inversion inversion
            yield!
                detectorParityTests
                    "Rust inversion"
                    Inversion
                    [
                        rust
                            [
                                ProducesFinding(FunctionName "flagged_deep", Some Medium)
                                StaysClean(FunctionName "clean_values")
                            ]
                    ]
            yield! detectorParityTests "inversion feedback" Inversion inversionFeedback
            yield!
                detectorParityTests
                    "TSX runtime numbers"
                    Magic
                    [
                        {
                            LanguageLabel = "TSX"
                            Language = TypeScript.tsxLanguageAdapter
                            Fixture = "tsx/magicNumbers.tsx"
                            Expectations =
                                [
                                    StaysClean(FunctionName "CleanConstant")
                                    ProducesFinding(FunctionName "FlaggedArrow", None)
                                    ProducesFinding(FunctionName "FlaggedFunctionExpression", None)
                                    ProducesFinding(FunctionName "FlaggedCallback", None)
                                    ProducesFinding(FunctionName "FlaggedNamed", None)
                                    StaysClean(FunctionName "CleanDefault")
                                ]
                        }
                        {
                            LanguageLabel = "TypeScript"
                            Language = TypeScript.typeScriptLanguageAdapter
                            Fixture = "typescript/anonymousMagicNumbers.ts"
                            Expectations =
                                [
                                    StaysClean(FunctionName "cleanConstant")
                                    ProducesFinding(FunctionName "flaggedArrow", None)
                                    ProducesFinding(FunctionName "flaggedFunctionExpression", None)
                                    ProducesFinding(FunctionName "flaggedCallback", None)
                                    ProducesFinding(FunctionName "flaggedNamed", None)
                                    StaysClean(FunctionName "cleanDefault")
                                ]
                        }
                    ]
            yield!
                detectorParityTests
                    "TSX components"
                    Complexity
                    [
                        fixture
                            "TSX"
                            TypeScript.tsxLanguageAdapter
                            "tsx/components.tsx"
                            [
                                ProducesFinding(FunctionName "FlaggedBranches", None)
                                StaysClean(FunctionName "CleanMarkup")
                            ]
                    ]
            yield! detectorParityTests "error shadowing" ErrorShadowing errorShadowing
            // Rust has no catch/finally construct; Result/Option propagation is a separate policy.
            yield!
                detectorParityTests
                    "Rust error-boundary limitation"
                    ErrorShadowing
                    [ rust [ StaysClean(FunctionName "clean_validator") ] ]
            yield! detectorParityTests "broad protected scope" ErrorShadowing broadScope
            yield! detectorParityTests "recovery dominance" RecoveryDominance recoveryDominance
            yield!
                detectorParityTests
                    "Rust recovery limitation"
                    RecoveryDominance
                    [ rust [ StaysClean(FunctionName "clean_validator") ] ]
            yield!
                detectorParityTests
                    "oversized recovery block (C++ has no finally)"
                    OversizedRecoveryBlock
                    oversizedRecovery
            yield!
                detectorParityTests
                    "Rust cleanup limitation"
                    OversizedRecoveryBlock
                    [ rust [ StaysClean(FunctionName "clean_validator") ] ]
        ]
    )
