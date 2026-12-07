// A `match` whose rules each name a case and hand over is a table: its flat rules are one outcome.

// clean — complexity 1: twelve flat rules, among them a pipeline, a construction, and parentheses
let cleanLookupTable kind =
    match kind with
    | Alpha -> "alpha"
    | Bravo -> label kind |> trim
    | Charlie -> Short "c"
    | Delta -> (label kind)
    | Echo -> "echo"
    | Foxtrot -> "foxtrot"
    | Golf -> "golf"
    | Hotel -> "hotel"
    | India -> "india"
    | Juliet -> "juliet"
    | Kilo -> "kilo"
    | _ -> "lima"

// flagged — complexity 12: every rule has two steps, so every rule is an outcome
let flaggedWorkingRules kind =
    match kind with
    | Alpha ->
        let text = label kind
        trim text
    | Bravo ->
        let text = label kind
        trim text
    | Charlie ->
        let text = label kind
        trim text
    | Delta ->
        let text = label kind
        trim text
    | Echo ->
        let text = label kind
        trim text
    | Foxtrot ->
        let text = label kind
        trim text
    | Golf ->
        let text = label kind
        trim text
    | Hotel ->
        let text = label kind
        trim text
    | India ->
        let text = label kind
        trim text
    | Juliet ->
        let text = label kind
        trim text
    | Kilo ->
        let text = label kind
        trim text
    | _ ->
        let text = label kind
        trim text

// clean — complexity 4: ten flat rules, a guarded rule, and a rule with a decision of its own
let cleanMostlyFlat kind ready =
    match kind with
    | Alpha -> "alpha"
    | Bravo -> "bravo"
    | Charlie -> "charlie"
    | Delta -> "delta"
    | Echo -> "echo"
    | Foxtrot -> "foxtrot"
    | Golf -> "golf"
    | Hotel -> "hotel"
    | India -> "india"
    | Juliet -> "juliet"
    | Kilo when ready -> "kilo"
    | _ -> if ready then "ready" else "waiting"
