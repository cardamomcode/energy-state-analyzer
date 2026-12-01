// # RuleSelection
//
// A host may run a subset of the rules: the CLI through `--only` and `--disable`, the editor through its
// per-detector settings. This module names the rules that can be switched by the same strings reports and
// `esa-ignore` use, turns a selection into detector options, and answers whether a rule is on for a given
// set of options. Thresholds are never changed here.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.RuleSelection

open Energy.Core.Config
open Energy.Core.Violation

/// Which rules a run reports.
type RuleSelection =
    | AllRules
    | OnlyRules of Set<ViolationType>
    | AllRulesExcept of Set<ViolationType>

/// The rules a host can switch on or off.
///
/// decision: `suppression` and `syntax-error` are absent. Both describe the trustworthiness of the report
/// itself, a stale directive or an incompletely parsed file, so no selection may hide them. `naming` is
/// absent because no detector emits it.
let selectableRules =
    [
        Nesting
        Complexity
        Cognitive
        Coherence
        Magic
        Parameters
        Inversion
        PrimitiveObsession
        MatchOpportunity
        LogicalControlFlow
        OpaqueBoolean
        ParseDontValidate
        ErrorShadowing
        RecoveryDominance
        OversizedRecoveryBlock
    ]

let private rulesByName =
    selectableRules
    |> List.map (fun rule -> violationTypeName rule, rule)
    |> Map.ofList

let private selectableNames =
    selectableRules |> List.map violationTypeName |> String.concat ", "

/// Parse a comma-separated list of rule names, such as `magic,coherence`, into a rule set.
///
/// decision: names are the `type` strings of the JSON report, so a rule is switched by the same word a
/// user reads in a finding or writes after `esa-ignore:`. Every unknown name is reported, and an empty
/// list is an error, because a selection that silently matched nothing would look like a clean run.
let parseRuleNames (raw: string) : Result<Set<ViolationType>, string> =
    let names =
        raw.Split(',')
        |> Array.map _.Trim()
        |> Array.filter (fun name -> name <> "")
        |> Array.toList

    let unknown =
        names |> List.filter (fun name -> not (Map.containsKey name rulesByName))

    match names, unknown with
    | [], _ -> Error("expected a comma-separated list of rules (" + selectableNames + ")")
    | _, [] -> names |> List.map (fun name -> Map.find name rulesByName) |> Set.ofList |> Ok
    | _ ->
        Error(
            "unknown rule "
            + String.concat ", " unknown
            + " (expected one of: "
            + selectableNames
            + ")"
        )

/// Report whether a selection includes a rule.
let private isSelected (selection: RuleSelection) (rule: ViolationType) =
    match selection with
    | AllRules -> true
    | OnlyRules rules -> Set.contains rule rules
    | AllRulesExcept rules -> not (Set.contains rule rules)

/// Narrow detector options to a selection, leaving thresholds untouched.
///
/// invariant: a selection only switches rules off. A rule the incoming options already disable stays
/// disabled, so a host toggle is never overridden by naming the rule in `OnlyRules`.
/// decision: `magic` covers both literal detectors because they share one report type. The three
/// error-boundary rules share one detector stage, which stays on while any of them is selected; each
/// then has its own switch.
let applyRuleSelection (selection: RuleSelection) (options: AnalyzeOptions) : AnalyzeOptions =
    let on rule = isSelected selection rule
    // Keep a switch on only when it was already on and its rule is selected.
    let keep rule enabled = enabled && on rule
    let boundary = options.ErrorShadowing

    let anyBoundaryRule =
        [ ErrorShadowing; RecoveryDominance; OversizedRecoveryBlock ] |> List.exists on

    { options with
        Nesting =
            { options.Nesting with
                Enabled = keep Nesting options.Nesting.Enabled
            }
        Cyclomatic =
            { options.Cyclomatic with
                Enabled = keep Complexity options.Cyclomatic.Enabled
            }
        Cognitive =
            { options.Cognitive with
                Enabled = keep Cognitive options.Cognitive.Enabled
            }
        Coherence =
            { options.Coherence with
                Enabled = keep Coherence options.Coherence.Enabled
            }
        MatchOpportunity =
            { options.MatchOpportunity with
                Enabled = keep MatchOpportunity options.MatchOpportunity.Enabled
            }
        ParameterCount =
            { options.ParameterCount with
                Enabled = keep Parameters options.ParameterCount.Enabled
            }
        MagicNumber =
            { options.MagicNumber with
                Enabled = keep Magic options.MagicNumber.Enabled
            }
        MagicString =
            { options.MagicString with
                Enabled = keep Magic options.MagicString.Enabled
            }
        PrimitiveObsession =
            {
                Enabled = keep PrimitiveObsession options.PrimitiveObsession.Enabled
            }
        OpaqueBoolean =
            { options.OpaqueBoolean with
                Enabled = keep OpaqueBoolean options.OpaqueBoolean.Enabled
            }
        ParseDontValidate =
            {
                Enabled = keep ParseDontValidate options.ParseDontValidate.Enabled
            }
        LogicalControlFlow =
            {
                Enabled = keep LogicalControlFlow options.LogicalControlFlow.Enabled
            }
        Inversion =
            {
                Enabled = keep Inversion options.Inversion.Enabled
            }
        ErrorShadowing =
            { boundary with
                Enabled = boundary.Enabled && anyBoundaryRule
                ProtectedScopeEnabled = keep ErrorShadowing boundary.ProtectedScopeEnabled
                RecoveryDominanceEnabled = keep RecoveryDominance boundary.RecoveryDominanceEnabled
                OversizedRecoveryBlockEnabled = keep OversizedRecoveryBlock boundary.OversizedRecoveryBlockEnabled
            }
    }

/// Report whether the given options leave a rule able to produce findings.
///
/// decision: `magic` counts as on only while both literal detectors are on. Suppressions use this to
/// decide whether an unused directive is stale, and a directive naming `magic` may have been written for
/// the detector that is off.
let isRuleEnabled (options: AnalyzeOptions) (rule: ViolationType) : bool =
    match rule with
    | Nesting -> options.Nesting.Enabled
    | Complexity -> options.Cyclomatic.Enabled
    | Cognitive -> options.Cognitive.Enabled
    | Coherence -> options.Coherence.Enabled
    | Magic -> options.MagicNumber.Enabled && options.MagicString.Enabled
    | Parameters -> options.ParameterCount.Enabled
    | Inversion -> options.Inversion.Enabled
    | PrimitiveObsession -> options.PrimitiveObsession.Enabled
    | MatchOpportunity -> options.MatchOpportunity.Enabled
    | LogicalControlFlow -> options.LogicalControlFlow.Enabled
    | OpaqueBoolean -> options.OpaqueBoolean.Enabled
    | ParseDontValidate -> options.ParseDontValidate.Enabled
    | ErrorShadowing -> options.ErrorShadowing.Enabled && options.ErrorShadowing.ProtectedScopeEnabled
    | RecoveryDominance ->
        options.ErrorShadowing.Enabled
        && options.ErrorShadowing.RecoveryDominanceEnabled
    | OversizedRecoveryBlock ->
        options.ErrorShadowing.Enabled
        && options.ErrorShadowing.OversizedRecoveryBlockEnabled
    | Naming
    | Suppression
    | SyntaxError -> true
