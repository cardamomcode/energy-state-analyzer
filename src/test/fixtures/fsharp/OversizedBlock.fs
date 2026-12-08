// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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

// flagged — low: the body of the condition has 12 steps
let flaggedOneSided order =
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

// flagged — low: the body of the loop has 11 steps
let flaggedLoop orders =
    for order in orders do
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

// clean — the body of the loop has exactly 10 steps
let cleanLoopAtTheLimit orders =
    for order in orders do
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

// flagged — low: the protected block has 11 steps
let flaggedProtectedBlock order =
    try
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
    with Failure _ ->
        hold order

// flagged — medium: the handler has 16 steps
let flaggedHandler order =
    try
        ship order
    with Failure _ ->
        recover order Step1
        recover order Step2
        recover order Step3
        recover order Step4
        recover order Step5
        recover order Step6
        recover order Step7
        recover order Step8
        recover order Step9
        recover order Step10
        recover order Step11
        recover order Step12
        recover order Step13
        recover order Step14
        recover order Step15
        recover order Step16

// flagged — low: the cleanup block has 11 steps
let flaggedCleanup order =
    try
        ship order
    finally
        release order Step1
        release order Step2
        release order Step3
        release order Step4
        release order Step5
        release order Step6
        release order Step7
        release order Step8
        release order Step9
        release order Step10
        release order Step11

// clean — every block of the boundary is short
let cleanBoundary order =
    try
        prepare order Step1
        ship order
    with Failure _ ->
        hold order

// flagged — low: the body of the condition has 11 steps, and the function does more around it
let flaggedCondition order =
    register order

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

    archive order
    ship order

// clean — a match whose rules only hand over is one step of the loop
let cleanTableInALoop orders =
    for order in orders do
        match order.Kind with
        | K1 -> handle1 order
        | K2 -> handle2 order
        | K3 -> handle3 order
        | K4 -> handle4 order
        | K5 -> handle5 order
        | K6 -> handle6 order
        | K7 -> handle7 order
        | K8 -> handle8 order
        | K9 -> handle9 order
        | K10 -> handle10 order
        | K11 -> handle11 order
        | K12 -> handle12 order
