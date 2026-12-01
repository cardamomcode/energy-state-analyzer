// # FunctionSprawl
//
// Function sprawl asks whether a file's free functions are one unit or a grab-bag. Functions are judged
// per named module scope. A scope past the count bar stays quiet when its functions mostly reference one
// another, share a small type vocabulary, or share a name word; otherwise the finding names the groups
// it falls into. Coherence.fs supplies the counted functions and composes this with the other checks.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.FunctionSprawl

open Energy.Core
open Energy.Core.Config

/// Decide cohesion from the type signal when it is confirmed, else fall back to the naming heuristic.
///
/// decision: a confirmed type signal (result is Measured, not InsufficientData) is authoritative and
/// short-circuits the naming heuristic entirely — both for a confirmed shared type (Result === true, e.g.
/// an F#-style module of one-verb-per-operation functions sharing no name prefix at all) and for confirmed
/// type diversity (Result === false), which must NOT be overridden by a coincidentally shared name prefix.
/// The naming heuristic only runs when the type signal is InsufficientData (too little type coverage to trust).
let private isCohesiveByNamingOrType
    (functions: LanguageAdapter.CallableView list)
    (thresholds: CoherenceThresholds)
    (typeResult: TypeCohesion.TypeCohesionResult)
    : bool =
    match typeResult with
    | TypeCohesion.Measured r -> r.Result
    | TypeCohesion.InsufficientData -> NamingCohesion.looksLikeSingleDomain functions thresholds.SingleDomainNameShare

/// Groups of functions a message names before it trails off.
let private maxGroupsShown = 2

/// Names listed for one group of functions before the rest are elided.
let private maxNamesShown = 4

/// Base types named in a type-diversity message.
let private maxTypesShown = 3

/// Name a callable for a message.
let displayName (callable: LanguageAdapter.CallableView) : string =
    callable.BindingName |> Option.defaultValue "(anonymous)"

/// Say where a set of functions comes apart: the groups that reference one another, and how many
/// functions reference none of the others.
///
/// decision: a finding names the groups so a reader can judge it without repeating the analysis. A
/// count alone asks for a refactoring and offers no place to start.
let private groupEvidence (groups: LanguageAdapter.CallableView list list) : string =
    /// Render one group as its first few names in braces.
    let describe (group: LanguageAdapter.CallableView list) =
        let names = group |> List.truncate maxNamesShown |> List.map displayName
        let more = if group.Length > maxNamesShown then [ "…" ] else []
        sprintf "{%s}" (String.concat ", " (names @ more))

    let collaborating = groups |> List.filter (fun group -> group.Length > 1)
    let standalone = groups.Length - collaborating.Length

    match collaborating with
    | [] -> "None of them reference one another."
    | shown ->
        let largest =
            shown
            |> List.truncate maxGroupsShown
            |> List.map describe
            |> String.concat " and "

        let alone =
            if standalone = 0 then
                ""
            else
                sprintf ", and %d stand alone" standalone

        sprintf
            "They form %d groups that never reference one another; the largest are %s%s."
            groups.Length
            largest
            alone

/// Name the types a diverse set of functions touches most.
let private typeEvidence (measured: TypeCohesion.MeasuredTypeCohesion) : string =
    measured.Usage
    |> List.truncate maxTypesShown
    |> List.map (fun (name, count) -> sprintf "%s ×%d" name count)
    |> String.concat ", "

/// Group free functions that share a name, in source order; each unnamed callable stands alone.
///
/// decision: free functions that share a name are one responsibility written several times —
/// Python `@overload` stubs beside their implementation, C++ overloads, Erlang arities, or the two
/// branches of a conditional-compilation block. Counting each spelling made a single overloaded
/// function read as sprawl. The large-function check still sees every definition.
let private responsibilities (functions: LanguageAdapter.CallableView list) : LanguageAdapter.CallableView list list =
    functions
    |> List.indexed
    |> List.groupBy (fun (index, callable) ->
        match callable.BindingName with
        | Some name when not (System.String.IsNullOrEmpty name) -> Choice1Of2 name
        | _ -> Choice2Of2 index)
    |> List.map (snd >> List.map snd)

/// The free functions of one responsibility scope, and the word a message uses for that scope.
type private FunctionScope =
    {
        // Every spelling of each responsibility; the first spelling stands for it in counts and names.
        Responsibilities: LanguageAdapter.CallableView list list
        Functions: LanguageAdapter.CallableView list
        Noun: string
    }

/// Find the start of the nearest named module that encloses a callable, or None at file level.
let private enclosingModuleStart (language: LanguageAdapter.LanguageAdapter) (callable: LanguageAdapter.CallableView) =
    let rec climb (node: TreeSitter.Node) =
        match TreeSitter.nodeParent node with
        | None -> None
        | Some parent when List.contains (TreeSitter.nodeType parent) language.ModuleScopeTypes ->
            Some(TreeSitter.nodeStartIndex parent)
        | Some parent -> climb parent

    if language.ModuleScopeTypes.IsEmpty then
        None
    else
        climb callable.Anchor

/// Split a file's free functions into the file's own and those of each named module inside it.
///
/// decision: a named module is a grouping the author already made, as a class is, so its functions
/// are judged together and apart from the rest of the file. Counting a file of four small modules as
/// one flat list of forty functions reported sprawl where the code had already been organized.
/// Same-named functions merge within a scope only, so `Json.encode` and `Xml.encode` stay distinct.
let private functionScopes
    (language: LanguageAdapter.LanguageAdapter)
    (functions: LanguageAdapter.CallableView list)
    : FunctionScope list =
    functions
    |> List.groupBy (enclosingModuleStart language)
    |> List.map (fun (moduleStart, members) ->
        let grouped = responsibilities members

        {
            Responsibilities = grouped
            Functions = grouped |> List.map List.head
            Noun = if Option.isSome moduleStart then "module" else "file"
        })

/// What the function-count check learned about one scope that failed every cohesion test.
type private SprawlEvidence =
    {
        Scope: FunctionScope
        Groups: LanguageAdapter.CallableView list list
        // The measurement when type diversity was found, None when coverage was too thin.
        Diverse: TypeCohesion.MeasuredTypeCohesion option
        AdmitsGrabBag: bool
    }

/// Word the finding for a sprawling scope, leading with measured type diversity when there is any.
let private sprawlMessage (evidence: SprawlEvidence) : string =
    let functions = evidence.Scope.Functions

    match evidence.Diverse with
    | Some diverse ->
        sprintf
            "File coherence warning: %d functions in one %s spanning %d unrelated types (most used: %s). %s Move each group next to the type it works on; an arbitrary split only relocates the coupling."
            functions.Length
            evidence.Scope.Noun
            diverse.DistinctTypes
            (typeEvidence diverse)
            (groupEvidence evidence.Groups)
    | None ->
        sprintf
            "File coherence warning: %d functions in one %s. %s If the groups belong to distinct domains, move them into existing cohesive modules; a new file only helps if it does not relocate the same imports and coupling."
            functions.Length
            evidence.Scope.Noun
            (groupEvidence evidence.Groups)

/// Grade a sprawling scope.
///
/// decision: high severity needs positive evidence of a grab-bag — measured type diversity or a
/// filename that admits it. A count past the bar with no shared name prefix is only an absence of
/// evidence for cohesion, so it stays medium however large the count.
let private sprawlSeverity (thresholds: CoherenceThresholds) (evidence: SprawlEvidence) : Violation.Severity =
    let hasPositiveEvidence = Option.isSome evidence.Diverse || evidence.AdmitsGrabBag

    if
        evidence.Scope.Functions.Length > thresholds.HighFunctionCount
        && hasPositiveEvidence
    then
        Violation.High
    else
        Violation.Medium

/// Flag files with too many unrelated functions (utils/helpers sprawl).
///
/// decision: lowers the flagging threshold from 12 to 8 functions when the filename itself signals a
/// grab-bag module (util/helper/common) — the name is treated as a proxy for "already known to lack a
/// single responsibility". Only ever sees free-standing functions, not class methods.
///
/// decision: functions that mostly reference one another are one unit factored into steps, and that
/// outranks both type diversity and naming. A module of helpers that call each other while touching
/// several supporting types was the detector's most common false positive on typed code.
let private checkFunctionCountSprawl
    (scope: FunctionScope)
    (fileName: string)
    (thresholds: CoherenceThresholds)
    (language: LanguageAdapter.LanguageAdapter)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    let functions = scope.Functions
    let isUtilsFile = NamingCohesion.isUtilsFileName fileName

    let bar =
        if isUtilsFile then
            thresholds.UtilsFileFunctionCount
        else
            thresholds.GenericFunctionCount

    if functions.Length <= bar then
        None
    else
        let typeResult =
            TypeCohesion.typeCohesionOfResponsibilities
                scope.Responsibilities
                language
                {
                    Diversity =
                        {
                            MaxDiversityRatio = thresholds.MaxTypeDiversityRatio
                            MinCoverage = thresholds.MinTypedCoverage
                        }
                    DominantTypeShare = thresholds.SingleDomainNameShare
                }

        let groups = ReferenceCohesion.referenceGroups functions

        // decision: an explicit utils/helper/common filename overrides every cohesion signal — a module
        // that already admits to being a grab-bag in its own name doesn't get to argue its way out.
        let singleDomain =
            (not isUtilsFile)
            && (ReferenceCohesion.largestGroupShare groups >= thresholds.SingleDomainNameShare
                || isCohesiveByNamingOrType functions thresholds typeResult)

        if singleDomain then
            None
        else
            // decision: anchored on the first function in the scope rather than line 0 — there is no
            // single worst offender for a count, but this lands the reader inside the code.
            let position = positions.toPosition (TreeSitter.nodeStartIndex functions.[0].Anchor)

            let evidence =
                {
                    Scope = scope
                    Groups = groups
                    Diverse =
                        match typeResult with
                        | TypeCohesion.Measured r when not r.Result -> Some r
                        | _ -> None
                    AdmitsGrabBag = isUtilsFile
                }

            Some
                {
                    Line = position.Line
                    Column = position.Column
                    Type = Violation.Coherence
                    Severity = sprawlSeverity thresholds evidence
                    Message = sprawlMessage evidence
                    Hotspots = []
                }

/// Report the scope with the most functions that fails every cohesion test, or None.
///
/// decision: the largest failing scope speaks for the file, so one file yields at most one
/// function-count finding however many named modules it holds.
let check
    (functions: LanguageAdapter.CallableView list)
    (fileName: string)
    (thresholds: CoherenceThresholds)
    (language: LanguageAdapter.LanguageAdapter)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    functionScopes language functions
    |> List.sortByDescending (fun scope -> scope.Functions.Length)
    |> List.tryPick (fun scope -> checkFunctionCountSprawl scope fileName thresholds language positions)
