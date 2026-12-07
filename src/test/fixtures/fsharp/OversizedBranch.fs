// A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.

// flagged — low: the second rule has 11 steps
let flaggedRule kind order =
    match kind with
    | Simple -> ship order
    | Custom ->
        prepare order Step1
        prepare order Step2
        prepare order Step3
        prepare order Step4
        prepare order Step5
        prepare order Step6
        prepare order Step7
        prepare order Step8
        prepare order Step9
        prepare order Step10
        ship order
    | _ -> None

// clean — the second rule has exactly 10 steps
let cleanRuleAtTheLimit kind order =
    match kind with
    | Simple -> ship order
    | Custom ->
        prepare order Step1
        prepare order Step2
        prepare order Step3
        prepare order Step4
        prepare order Step5
        prepare order Step6
        prepare order Step7
        prepare order Step8
        prepare order Step9
        ship order
    | _ -> None

// flagged — medium: the else branch has 16 steps
let flaggedElseBranch order =
    if order.Ready then
        ship order
    else
        prepare order Step1
        prepare order Step2
        prepare order Step3
        prepare order Step4
        prepare order Step5
        prepare order Step6
        prepare order Step7
        prepare order Step8
        prepare order Step9
        prepare order Step10
        prepare order Step11
        prepare order Step12
        prepare order Step13
        prepare order Step14
        prepare order Step15
        ship order

// clean — an `if` without an alternative is left to the inversion rule
let cleanOneSided order =
    if order.Ready then
        prepare order Step1
        prepare order Step2
        prepare order Step3
        prepare order Step4
        prepare order Step5
        prepare order Step6
        prepare order Step7
        prepare order Step8
        prepare order Step9
        prepare order Step10
        prepare order Step11
        prepare order Step12

    ship order

// flagged — low: the function expression has 11 steps
let flaggedFunctionExpression orders =
    orders
    |> List.iter (fun order ->
        prepare order Step1
        prepare order Step2
        prepare order Step3
        prepare order Step4
        prepare order Step5
        prepare order Step6
        prepare order Step7
        prepare order Step8
        prepare order Step9
        prepare order Step10
        ship order |> ignore)

// clean — one expression is one step, however many lines it is broken over
let cleanLongExpression kind order =
    match kind with
    | Simple -> ship order
    | _ ->
        order
        |> prepareWith Step1
        |> prepareWith Step2
        |> prepareWith Step3
        |> prepareWith Step4
        |> prepareWith Step5
        |> prepareWith Step6
        |> prepareWith Step7
        |> prepareWith Step8
        |> prepareWith Step9
        |> prepareWith Step10
        |> prepareWith Step11
        |> prepareWith Step12
        |> ship
