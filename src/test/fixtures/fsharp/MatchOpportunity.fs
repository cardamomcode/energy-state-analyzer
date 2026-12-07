module MatchOpportunity

// clean — not flagged by match opportunity
let cleanMixedConditions a b c =
    if a > 10 then 1
    elif b = "urgent" then 2
    elif c = None then 3
    else 0

// flagged — match opportunity (low)
let flaggedThreeWayChain status =
    if status = "open" then 1
    elif status = "closed" then 2
    elif status = "pending" then 3
    else 0

// clean — not flagged by match opportunity: inequality excludes values instead of dispatching
let cleanInequalityChain status =
    if status <> "open" then 1
    elif status <> "closed" then 2
    elif status <> "pending" then 3
    else 0

// flagged — match opportunity: a literal on the left does not break the chain
let flaggedLiteralOnTheLeft status =
    if status = "open" then 1
    elif "closed" = status then 2
    elif status = "pending" then 3
    else 0
