module MagicString

// clean — not flagged by magic string
let cleanValues (name: string) = sprintf "user %s not found" name

// flagged — magic string
let flaggedMagicString (status: string) =
    if status = "pending" then 1
    elif status = "pending" then 2
    else 0

// flagged — magic string
let flaggedCasePattern (event: string option) =
    match event with
    | Some "started" -> 1
    | Some("started" | "stopped") -> 2
    | _ -> 0

// clean — not flagged by magic string
let cleanCaseResult (event: string) =
    match event with
    | "opened" -> "result"
    | _ -> "result"

// flagged — magic string
let flaggedInequality (status: string) (other: string) =
    status <> "archived" && other <> "archived"

// clean — not flagged by magic string; F# looks keys up through Map functions, which are not modeled
let cleanKeyLookupLimitation (config: Map<string, string>) =
    Map.tryFind "region" config, Map.tryFind "region" config

// flagged — magic string: a verbatim string is the same string as a plain one
let flaggedVerbatim (mode: string) (other: string) =
    mode = @"verbatim" || other = "verbatim"

// flagged — magic string: a triple-quoted string is the same string as a plain one
let flaggedTripleQuoted (mode: string) (other: string) =
    mode = """tripled""" || other = "tripled"

// clean — not flagged by magic string; an interpolated string is a template
let cleanInterpolated (mode: string) (other: string) =
    mode = $"templated" || other = $"templated"

// flagged — magic string: a literal on the left of a comparison is compared like one on the right
let flaggedLiteralOnTheLeft (mode: string) (other: string) =
    "leftward" = mode || "leftward" = other
