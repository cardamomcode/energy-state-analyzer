// # RuleSelectionTests
//
// A rule selection narrows which rules a run reports without touching thresholds. These cases pin the
// rule names a host accepts, how a selection maps onto detector switches (including the two shared
// cases, `magic` and the error-boundary family), and that a partial run does not report suppressions of
// switched-off rules as unused.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.RuleSelectionTests

open Scriptorium.Quill
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Analyze
open Energy.Core.Config
open Energy.Core.RuleSelection
open Energy.Core.Suppressions
open Energy.Core.Violation
open Energy.Languages.Python
open Energy.Tests.TestUtils

/// Default options narrowed to a selection.
let private selected selection =
    applyRuleSelection selection defaultAnalyzeOptions

/// Report whether a parse failed with a message containing the given text.
let private failsWith (text: string) (result: Result<Set<ViolationType>, string>) =
    match result with
    | Error message -> message.Contains text
    | Ok _ -> false

let private parsingTests =
    [
        test (
            "rule names are the report type strings, comma-separated, with surrounding spaces ignored",
            fun _ ->
                assertThat
                    (parseRuleNames "magic, primitive-obsession ,complexity")
                    (isEqualTo (Ok(Set.ofList [ Magic; PrimitiveObsession; Complexity ])))
        )
        test (
            "every unknown name is reported with the accepted names",
            fun _ ->
                let result = parseRuleNames "magic,nseting,cylomatic"
                assertThat (failsWith "nseting, cylomatic" result) isTrue
                assertThat (failsWith "nesting" result) isTrue
        )
        test (
            "an empty list is an error, not an empty selection",
            fun _ -> assertThat (failsWith "expected a comma-separated list" (parseRuleNames " , ")) isTrue
        )
        test (
            "suppression, syntax-error, and naming cannot be selected",
            fun _ ->
                for name in [ "suppression"; "syntax-error"; "naming" ] do
                    assertThat (failsWith "unknown rule" (parseRuleNames name)) isTrue
        )
    ]

let private mappingTests =
    [
        test (
            "disabling one rule switches off exactly that rule",
            fun _ ->
                for rule in selectableRules do
                    let options = selected (AllRulesExcept(Set.singleton rule))

                    for other in selectableRules do
                        assertThat (isRuleEnabled options other) (isEqualTo (other <> rule))
        )
        test (
            "selecting one rule switches off every other rule",
            fun _ ->
                for rule in selectableRules do
                    let options = selected (OnlyRules(Set.singleton rule))

                    for other in selectableRules do
                        assertThat (isRuleEnabled options other) (isEqualTo (other = rule))
        )
        test (
            "magic covers both literal detectors",
            fun _ ->
                let off = selected (AllRulesExcept(Set.singleton Magic))
                assertThat off.MagicNumber.Enabled isFalse
                assertThat off.MagicString.Enabled isFalse
        )
        test (
            "the error-boundary stage stays on while any of its three rules is selected",
            fun _ ->
                let onlyDominance = selected (OnlyRules(Set.singleton RecoveryDominance))
                assertThat onlyDominance.ErrorShadowing.Enabled isTrue
                assertThat onlyDominance.ErrorShadowing.ProtectedScopeEnabled isFalse
                assertThat onlyDominance.ErrorShadowing.OversizedRecoveryBlockEnabled isFalse

                let noBoundaryRule = selected (OnlyRules(Set.singleton Nesting))
                assertThat noBoundaryRule.ErrorShadowing.Enabled isFalse
        )
        test (
            "a selection never switches on a rule the options already disable",
            fun _ ->
                let hostDisabled =
                    { defaultAnalyzeOptions with
                        Nesting =
                            { defaultAnalyzeOptions.Nesting with
                                Enabled = false
                            }
                    }

                let options = applyRuleSelection (OnlyRules(Set.singleton Nesting)) hostDisabled
                assertThat options.Nesting.Enabled isFalse
        )
        test (
            "a selection leaves thresholds untouched",
            fun _ ->
                let options = selected (OnlyRules(Set.singleton Complexity))

                assertThat
                    options.Cyclomatic.MediumThreshold
                    (isEqualTo defaultAnalyzeOptions.Cyclomatic.MediumThreshold)

                assertThat options.Nesting.HighThreshold (isEqualTo defaultAnalyzeOptions.Nesting.HighThreshold)
        )
    ]

let private suppressionTests =
    let unusedNotes isRuleEnabled source =
        (applySuppressionsWhere isRuleEnabled [] source).SuppressionNotes.Length

    let withoutMagic = isRuleEnabled (selected (AllRulesExcept(Set.singleton Magic)))

    [
        test (
            "a directive naming a switched-off rule is not reported as unused",
            fun _ -> assertThat (unusedNotes withoutMagic "x = 42  # esa-ignore: magic\n") (isEqualTo 0)
        )
        test (
            "a directive naming only rules that are on is still reported as unused",
            fun _ -> assertThat (unusedNotes withoutMagic "x = 42  # esa-ignore: nesting\n") (isEqualTo 1)
        )
        test (
            "a bare directive is not reported as unused while any rule is switched off",
            fun _ ->
                assertThat (unusedNotes withoutMagic "x = 42  # esa-ignore\n") (isEqualTo 0)
                assertThat (unusedNotes (fun _ -> true) "x = 42  # esa-ignore\n") (isEqualTo 1)
        )
        test (
            "an unknown type name is still reported whatever is switched off",
            fun _ -> assertThat (unusedNotes withoutMagic "x = 42  # esa-ignore: nseting\n") (isEqualTo 2)
        )
    ]

let private pipelineTests =
    [
        testAsync (
            "the full pipeline reports the other error-boundary rules when broad protected scope is disabled",
            fun _ ->
                toAsync (
                    task {
                        let! source, tree = parseFixture pythonLanguageAdapter "python/recovery_rules.py"

                        let kinds selection =
                            analyzeWith
                                (selected selection)
                                {
                                    Source = source
                                    Tree = tree
                                    Language = pythonLanguageAdapter
                                    FileName = "recovery_rules.py"
                                }
                            |> _.Violations
                            |> List.map _.Type
                            |> Set.ofList

                        let everything = kinds AllRules
                        assertThat (Set.contains ErrorShadowing everything) isTrue

                        let withoutScope = kinds (AllRulesExcept(Set.singleton ErrorShadowing))
                        assertThat (Set.contains ErrorShadowing withoutScope) isFalse
                        assertThat (Set.contains RecoveryDominance withoutScope) isTrue
                        assertThat (Set.contains OversizedRecoveryBlock withoutScope) isTrue

                        let onlyDominance = kinds (OnlyRules(Set.singleton RecoveryDominance))
                        assertThat (Set.contains RecoveryDominance onlyDominance) isTrue

                        assertThat
                            (Set.remove RecoveryDominance onlyDominance
                             |> Set.remove Suppression
                             |> Set.count)
                            (isEqualTo 0)
                    }
                )
        )
    ]

let tests =
    testList ("Rule selection", parsingTests @ mappingTests @ suppressionTests @ pipelineTests)
