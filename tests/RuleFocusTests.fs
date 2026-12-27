// # RuleFocusTests
//
// This suite covers the rule focus: which findings it shows, how it is described and offered, and how it is
// kept between sessions. It needs no module and no editor.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.RuleFocusTests

open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Core.Violation
open Energy.Extension.RuleFocus.Model

/// One finding of a type; the rest of it plays no part in the focus.
let private finding (kind: ViolationType) : EnergyViolation =
    {
        Line = 1
        Column = 0
        Type = kind
        Severity = Low
        Message = ""
        Hotspots = []
    }

/// Run the named rule-focus scenarios below.
let tests =
    testList (
        "Extension rule focus",
        [
            test (
                "a focus shows the findings of its rules alone, in the order they came in",
                fun _ ->
                    let shown =
                        [ finding Nesting; finding Magic; finding Complexity; finding Magic ]
                        |> focused (focusOn [ Magic; Complexity ])

                    assertThat (shown |> List.map _.Type) (isEqualTo [ Magic; Complexity; Magic ])
            )
            test (
                "a syntax error is shown under a focus on other rules",
                fun _ ->
                    let shown =
                        [ finding Nesting; finding SyntaxError; finding Magic ]
                        |> focused (focusOn [ Magic ])

                    assertThat (shown |> List.map _.Type) (isEqualTo [ SyntaxError; Magic ])
            )
            test (
                "the focus on all rules shows every finding and is not narrowed",
                fun _ ->
                    let findings = [ finding Nesting; finding SyntaxError ]
                    assertThat (focused allRules findings) (isEqualTo findings)
                    assertThat (isNarrowed allRules) isFalse
                    assertThat (describe allRules) (isEqualTo "")
            )
            test (
                "a focus on no rule, or on every rule, is the focus on all of them",
                fun _ ->
                    assertThat (focusOn []) (isEqualTo allRules)
                    assertThat (focusOn allViolationTypes) (isEqualTo allRules)
            )
            test (
                "two focuses on the same rules are equal, however the rules were given",
                fun _ -> assertThat (focusOn [ Magic; Nesting; Magic ]) (isEqualTo (focusOn [ Nesting; Magic ]))
            )
            test (
                "a description names up to three rules by their report names and counts the rest",
                fun _ ->
                    assertThat (describe (focusOn [ Magic ])) (isEqualTo "magic")

                    assertThat
                        (describe (focusOn [ Magic; Nesting; Complexity ]))
                        (isEqualTo "nesting, complexity, magic")

                    assertThat
                        (describe (focusOn [ Magic; Nesting; Complexity; Cognitive; Inversion ]))
                        (isEqualTo "nesting, complexity, cognitive and 2 more")
            )
            test (
                "a focus is read back from the names it is kept by, and a name no rule has is passed over",
                fun _ ->
                    let focus = focusOn [ OversizedBlock; Magic ]
                    assertThat (storedNames focus) (isEqualTo [ "magic"; "oversized-block" ])
                    assertThat (ofStoredNames (storedNames focus)) (isEqualTo focus)
                    assertThat (ofStoredNames [ "magic"; "retired-rule" ]) (isEqualTo (focusOn [ Magic ]))
                    assertThat (ofStoredNames [ "retired-rule" ]) (isEqualTo allRules)
                    assertThat (storedNames allRules) (isEqualTo [])
            )
            test (
                "every rule is offered, with those of a narrowed focus picked and none picked under all rules",
                fun _ ->
                    let picked focus =
                        choicesOf focus |> List.filter _.Picked |> List.map _.Name

                    assertThat (List.length (choicesOf allRules)) (isEqualTo (List.length allViolationTypes))
                    assertThat (picked allRules) (isEqualTo [])
                    assertThat (picked (focusOn [ Magic; Cognitive ])) (isEqualTo [ "cognitive"; "magic" ])

                    assertThat
                        (choicesOf allRules |> List.find (fun choice -> choice.Name = "magic")).RuleId
                        (isEqualTo "ESA006")
            )
        ]
    )
