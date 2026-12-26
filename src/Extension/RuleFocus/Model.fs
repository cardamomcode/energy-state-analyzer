// # Model
//
// The rule focus: the rules whose findings the editor and the High Energy Files view show for now. It narrows
// what is shown, never what is analyzed. It knows nothing of the editor, so it is tested under plain Node.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.RuleFocus.Model

open Energy.Core.Violation

/// The rules whose findings are shown: all of them, or some.
///
/// invariant: a focus on some rules holds at least one and not every rule, in the order of
/// `allViolationTypes`, so two focuses on the same rules are equal. `focusOn` is the only way to make one.
type Focus =
    private
    | AllRules
    | Rules of ViolationType list

/// The focus that shows the findings of every rule.
let allRules = AllRules

/// The focus on some rules. No rule, or every rule, is the focus on all of them.
let focusOn (rules: ViolationType list) : Focus =
    match allViolationTypes |> List.filter (fun rule -> List.contains rule rules) with
    | [] -> AllRules
    | chosen when chosen = allViolationTypes -> AllRules
    | chosen -> Rules chosen

/// Whether a focus leaves the findings of some rule out.
let isNarrowed (focus: Focus) : bool = focus <> AllRules

/// Whether a focus shows the findings of a rule.
let shows (focus: Focus) (rule: ViolationType) : bool =
    match focus with
    | AllRules -> true
    | Rules rules -> List.contains rule rules

/// The findings a focus shows, in the order they came in.
///
/// decision: a syntax error is shown under every focus. It says the parser could not read the file, so the
/// rules in focus saw an incomplete tree; without it such a file is indistinguishable from one they do not flag.
let focused (focus: Focus) (violations: EnergyViolation list) : EnergyViolation list =
    violations
    |> List.filter (fun violation -> violation.Type = SyntaxError || shows focus violation.Type)

/// How many rules a description names before it counts the rest.
let private namedRules = 3

/// What a view says of a narrowed focus, by the names the reports give the rules; nothing for the focus on
/// all rules.
let describe (focus: Focus) : string =
    match focus with
    | AllRules -> ""
    | Rules rules ->
        let names =
            rules
            |> List.truncate namedRules
            |> List.map violationTypeName
            |> String.concat ", "

        let unnamed = List.length rules - namedRules

        if unnamed > 0 then
            $"%s{names} and %d{unnamed} more"
        else
            names

/// The names a focus is kept by between sessions; none for the focus on all rules.
let storedNames (focus: Focus) : string list =
    match focus with
    | AllRules -> []
    | Rules rules -> rules |> List.map violationTypeName

/// The focus that was kept by these names.
///
/// decision: a name no rule has is passed over, so a focus kept by a version with other rules still opens.
let ofStoredNames (names: string list) : Focus =
    names |> List.choose tryParseViolationType |> focusOn

/// A rule as the reader is offered it.
type Choice =
    {
        /// The name the reports give the rule, which `ofStoredNames` reads back.
        Name: string
        RuleId: string
        /// Whether a narrowed focus holds the rule.
        Picked: bool
    }

/// Every rule as the reader is offered it under a focus. Under the focus on all rules none is picked, as
/// picking none asks for all.
let choicesOf (focus: Focus) : Choice list =
    allViolationTypes
    |> List.map (fun rule ->
        {
            Name = violationTypeName rule
            RuleId = violationRuleId rule
            Picked = isNarrowed focus && shows focus rule
        })
