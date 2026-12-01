// # Suppressions
//
// Source directives are applied after every detector has produced its findings. The raw-text parser
// records line or file scope, recognized rule names, and unknown names; filtering credits only the first
// matching directive. Unknown or unused directives create low-severity notes, keeping stale suppression
// debt visible rather than silently hiding it.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.Suppressions

open System.Text.RegularExpressions
open Energy.Core.Violation

/// Capture-group indices into the suppression-directive regular expression.
///
/// decision: these are the capture-group indices of directivePattern (group 1 = comment marker,
/// group 2 = optional `-file`, group 3 = suppression types); named constants make the indexed reads
/// below self-documenting instead of bare magic numbers. They sit at the top of the module so this
/// choice is visible rather than hidden next to their use sites.
let private scopeGroupIndex = 2
/// Capture index containing the optional comma-separated rule names in a suppression directive.
let private typeGroupIndex = 3

/// Line directives cover their own line and, when standalone, the immediately following line; File
/// directives cover the whole source.
type SuppressionScope =
    | Line
    | File

/// Parsed directive location, scope, optional allowed rule set, unknown names, and standalone status.
/// Types=None means all rules; Some empty means no recognized rules.
type Suppression =
    {
        Line: int
        Column: int
        Scope: SuppressionScope
        Types: Set<ViolationType> option
        UnknownTypes: string list
        Standalone: bool
    }

/// Remaining detector findings plus independent notes for invalid or unused suppression directives.
type ApplySuppressionsResult =
    {
        Violations: EnergyViolation list
        SuppressionNotes: EnergyViolation list
    }

/// Recognize end-of-line hash, double-slash, or percent directives with optional file scope and rule
/// names in raw source text.
///
/// decision: the percent marker matches a whole run (`%`, `%%`, `%%%`) because Erlang convention writes
/// line comments as `%%`. Matching only the last `%` would leave one before the match and make a
/// directive on its own line look like trailing code, so it would not cover the line below.
let private directivePattern =
    Regex("(//|#|%+)\\s*esa-ignore(-file)?(?::\\s*([\\w,\\s-]+))?\\s*$")

/// Maps kebab-case directive names to their internal violation types.
///
/// decision: directive type names mirror `violationTypeName` (the JSON/report contract) rather than
/// the detector's internal `Name`, so a user copies the exact string from any report. Multi-word
/// types are kebab-case (`primitive-obsession`), matching docs and CLI output.
let private knownTypes =
    [
        "nesting", Nesting
        "complexity", Complexity
        "cognitive", Cognitive
        "naming", Naming
        "coherence", Coherence
        "magic", Magic
        "parameters", Parameters
        "inversion", Inversion
        "primitive-obsession", PrimitiveObsession
        "match-opportunity", MatchOpportunity
        "logical-control-flow", LogicalControlFlow
        "opaque-boolean", OpaqueBoolean
        "parse-dont-validate", ParseDontValidate
        "error-shadowing", ErrorShadowing
        "recovery-dominance", RecoveryDominance
        "oversized-recovery-block", OversizedRecoveryBlock
        "suppression", Suppression
        "syntax-error", SyntaxError
    ]
    |> Map.ofList

/// Parses a type list conservatively: a bare directive means every type, but a list containing only
/// misspellings means no type at all and therefore cannot accidentally suppress unrelated findings.
let private parseTypeList (raw: string) =
    if System.String.IsNullOrWhiteSpace raw then
        None, []
    else
        let tokens =
            raw.Split(',')
            |> Array.map _.Trim()
            |> Array.filter (fun token -> token <> "")
            |> Array.toList

        let types, unknownTypes =
            tokens
            |> List.fold
                (fun (types, unknownTypes) token ->
                    match Map.tryFind token knownTypes with
                    | Some violationType -> Set.add violationType types, unknownTypes
                    | None -> types, unknownTypes @ [ token ])
                (Set.empty, [])

        Some types, unknownTypes

/// Locate esa-ignore suppression directives in raw source text.
///
/// decision: scans source text rather than AST comment nodes because the directive marker is identical
/// across languages while each tree-sitter grammar represents comments differently.
let parseSuppressions (sourceText: string) : Suppression list =
    sourceText.Split('\n')
    |> Array.mapi (fun line lineText ->
        let matched = directivePattern.Match lineText

        if not matched.Success then
            None
        else
            let types, unknownTypes = parseTypeList matched.Groups.[typeGroupIndex].Value

            Some
                {
                    Line = line
                    Column = matched.Index
                    Scope =
                        if matched.Groups.[scopeGroupIndex].Success then
                            File
                        else
                            Line
                    Types = types
                    UnknownTypes = unknownTypes
                    Standalone = lineText.Substring(0, matched.Index).Trim() = ""
                })
    |> Array.choose id
    |> Array.toList

/// Check the directive's file or line coverage, extending standalone line directives to exactly the next
/// line.
let private coversLine suppression violationLine =
    match suppression.Scope with
    | File -> true
    | Line ->
        violationLine = suppression.Line
        || (suppression.Standalone && violationLine = suppression.Line + 1)

/// Accept every rule for a bare directive, or only rules present in its explicit set.
let private matchesType suppression violationType =
    suppression.Types |> Option.forall (Set.contains violationType)

/// Build a low-severity suppression finding at a directive's own position.
let private directiveNote suppression message =
    {
        Line = suppression.Line
        Column = suppression.Column
        Type = Suppression
        Severity = Low
        Message = message
        Hotspots = []
    }

/// Report the unknown type names a directive lists, if any, as one finding.
let private unknownTypeNotes suppression =
    if suppression.UnknownTypes.IsEmpty then
        []
    else
        [
            sprintf
                "esa-ignore names unknown violation type(s): %s."
                (System.String.Join(", ", suppression.UnknownTypes))
            |> directiveNote suppression
        ]

/// Report a directive that suppressed nothing.
let private unusedNote suppression =
    let scopeText = if suppression.Scope = File then "file-wide " else ""

    sprintf "Unused %sesa-ignore — no matching violation found. Remove it or fix the type list." scopeText
    |> directiveNote suppression

/// Report whether a directive could have been written for a rule that is switched off in this run: a
/// typed directive naming such a rule, or a bare directive while any rule is off.
let private mayTargetDisabledRule (isRuleEnabled: ViolationType -> bool) suppression =
    match suppression.Types with
    | Some types -> types |> Set.exists (isRuleEnabled >> not)
    | None -> knownTypes |> Map.exists (fun _ rule -> not (isRuleEnabled rule))

/// Drop suppressed violations and flag unknown or unused suppression directives, given which rules are on.
///
/// decision: emits a low-severity finding for unknown or unused directives so suppression debt is
/// visible; filtering a violation is never allowed to turn a stale comment into a silent no-op.
/// decision: a directive is not reported as unused when it may target a rule that is switched off. The
/// finding it suppresses was never produced, so the run cannot tell a stale directive from a needed one,
/// and a partial run (`--only complexity`) must not tell users to delete every other suppression.
let applySuppressionsWhere
    (isRuleEnabled: ViolationType -> bool)
    (violations: EnergyViolation list)
    (sourceText: string)
    : ApplySuppressionsResult =
    let suppressions = parseSuppressions sourceText |> List.indexed
    let rulesMayBeOff = mayTargetDisabledRule isRuleEnabled

    if suppressions.IsEmpty then
        {
            Violations = violations
            SuppressionNotes = []
        }
    else
        let remaining, suppressedCounts =
            violations
            |> List.fold
                (fun (remaining, counts) violation ->
                    match
                        suppressions
                        |> List.tryFind (fun (_, suppression) ->
                            coversLine suppression violation.Line && matchesType suppression violation.Type)
                    with
                    | Some(index, _) -> remaining, Map.change index (Option.defaultValue 0 >> (+) 1 >> Some) counts
                    | None -> violation :: remaining, counts)
                ([], Map.empty)

        let notes =
            suppressions
            |> List.collect (fun (index, suppression) ->
                let isUsed = Map.containsKey index suppressedCounts || rulesMayBeOff suppression

                unknownTypeNotes suppression
                @ (if isUsed then [] else [ unusedNote suppression ]))

        {
            Violations = List.rev remaining
            SuppressionNotes = notes
        }

/// Drop suppressed violations and flag unknown or unused suppression directives with every rule on.
let applySuppressions (violations: EnergyViolation list) (sourceText: string) : ApplySuppressionsResult =
    applySuppressionsWhere (fun _ -> true) violations sourceText
