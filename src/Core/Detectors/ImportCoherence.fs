// # ImportCoherence
//
// Import coherence distinguishes many dependency sources from the local vocabulary introduced by members,
// wildcards, or F# sibling opens. Each signal that crosses its bar is reported on the import that causes
// it, with a severity taken from that signal's own size. Adapter-normalized imports preserve visibility kind and aliases; Kotlin uses its
// documented higher member fan-out threshold.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.ImportCoherence

open Energy.Core
open Energy.Core.Config

/// Name the F# adapter id as a literal so it works in both comparisons and match patterns.
[<Literal>]
let private FSharpLanguageId = "fsharp"

/// Kotlin's explicit import style needs a higher member fan-out bar for large external APIs.
let private kotlinMemberImportFanOutThreshold = 30

/// F# `open` brings a module's members into lexical scope. A project-configured number of siblings
/// under one parent (seven by default) is therefore a different signal from unrelated dependencies:
/// their values can shadow each other and an unqualified reference no longer says where it came from.
let private mostOpenedFSharpSiblingNamespace
    (importSources: Set<string>)
    (siblingOpenThreshold: int)
    : (string * int) option =
    importSources
    |> Set.toList
    |> List.choose (fun source ->
        let lastSeparator = source.LastIndexOf('.')

        if lastSeparator > 0 && lastSeparator < source.Length - 1 then
            Some(source.Substring(0, lastSeparator))
        else
            None)
    |> List.countBy id
    |> List.filter (fun (_, count) -> count >= siblingOpenThreshold)
    |> List.sortByDescending snd
    |> List.tryHead

/// Name the module that supplies an imported member.
///
/// decision: a Rust use tree records a nested member with its path (`b::X` from `a`), so the
/// supplying module is the source extended by that path. A plain name comes from the source itself.
let private supplyingModule (source: string) (binding: LanguageAdapter.ImportBinding) : string =
    match binding.ImportedName.LastIndexOf("::", System.StringComparison.Ordinal) with
    | -1 -> source
    | separator -> source + "::" + binding.ImportedName.Substring(0, separator)

/// Count distinct member names per supplying module and return the largest one meeting the
/// inclusive fan-out threshold, or None.
///
/// decision: a name imported again, for example by a function-local import repeated in several
/// functions, adds no vocabulary, so each imported name counts once per source.
let private widestMemberImportFanOut
    (imports: LanguageAdapter.ImportInfo list)
    (memberImportFanOutThreshold: int)
    : (string * int) option =
    imports
    |> List.filter (fun importInfo -> importInfo.Kind = LanguageAdapter.Members)
    |> List.collect (fun importInfo ->
        importInfo.Bindings
        |> List.map (fun binding -> supplyingModule importInfo.Source binding, binding.ImportedName))
    |> List.distinct
    |> List.countBy fst
    |> List.filter (fun (_, count) -> count >= memberImportFanOutThreshold)
    |> List.sortByDescending snd
    |> List.tryHead

/// Select the member fan-out threshold for a language.
///
/// decision: Kotlin uses a fixed higher bar because explicit one-declaration-per-import syntax is
/// idiomatic for large external APIs; the project-configured threshold remains the policy for other
/// languages.
let private memberImportFanOutThreshold (languageId: string) (coherence: CoherenceThresholds) : int =
    if languageId = "kotlin" then
        kotlinMemberImportFanOutThreshold
    else
        coherence.MemberImportFanOutThreshold

/// Build one import finding at an import statement, or at the top of the file when none is known.
let private finding
    (positions: Position.PositionLookup)
    (site: CoherenceCollection.ImportSite option)
    (severity: Violation.Severity)
    (message: string)
    : Violation.EnergyViolation =
    let position: Position.Position =
        match site with
        | Some site -> positions.toPosition (TreeSitter.nodeStartIndex site.Node)
        | None -> { Line = 0; Column = 0 }

    {
        Line = position.Line
        Column = position.Column
        Type = Violation.Coherence
        Severity = severity
        Message = message
        Hotspots = []
    }

/// A fan-out or sibling count this many times its bar is reported at high severity.
let private highSeverityMultiple = 2

/// Report the module that supplies the most imported names, on the first import that draws from it.
let private memberFanOutFinding
    (sites: CoherenceCollection.ImportSite list)
    (threshold: int)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    widestMemberImportFanOut (sites |> List.map _.Info) threshold
    |> Option.map (fun (source, bindingCount) ->
        let site =
            sites
            |> List.tryFind (fun site ->
                site.Info.Bindings
                |> List.exists (fun binding -> supplyingModule site.Info.Source binding = source))

        finding
            positions
            site
            (if bindingCount >= highSeverityMultiple * threshold then
                 Violation.High
             else
                 Violation.Medium)
            (sprintf
                "Import member fan-out: %d declarations from %s enter this file's local vocabulary. This is a broad API surface even though it is one dependency; review whether it is an intentional composition boundary, otherwise depend on a smaller cohesive API. Do not replace explicit imports with a wildcard import."
                bindingCount
                source))

/// Report wildcard imports on the first one, naming the scopes they open.
let private wildcardFinding
    (sites: CoherenceCollection.ImportSite list)
    (positions: Position.PositionLookup)
    : Violation.EnergyViolation option =
    match sites |> List.filter (fun site -> site.Info.Kind = LanguageAdapter.Wildcard) with
    | [] -> None
    | first :: _ as wildcards ->
        let sources =
            wildcards |> List.map _.Info.Source |> List.distinct |> String.concat ", "

        Some(
            finding
                positions
                (Some first)
                Violation.Medium
                (sprintf
                    "Import scope pollution: a wildcard import makes an entire external scope available without qualification (%s). Prefer explicit imports so symbol origins and collisions remain visible."
                    sources)
        )

/// Name the parent a dotted, slashed, or `::`-separated source sits beneath, when it has one.
let private parentOf (source: string) : string option =
    let lastSeparator =
        [ '.'; '/'; ':' ]
        |> List.map (fun separator -> source.LastIndexOf separator)
        |> List.max

    let parent =
        if lastSeparator > 0 then
            source.Substring(0, lastSeparator)
        else
            ""

    match parent.TrimEnd([| '.'; '/'; ':' |]) with
    | "" -> None
    | trimmed -> Some trimmed

/// Parent modules named in a breadth message.
let private maxFamiliesShown = 3

/// Describe which parents supply two or more of a file's dependencies, largest first, as a clause a
/// message can append; empty when every dependency stands alone.
let private familyEvidence (dependencies: Set<string>) : string =
    let families =
        dependencies
        |> Set.toList
        |> List.choose parentOf
        |> List.countBy id
        |> List.filter (fun (_, count) -> count > 1)
        |> List.sortByDescending snd
        |> List.truncate maxFamiliesShown
        |> List.map (fun (parent, count) -> sprintf "%s (%d)" parent count)

    match families with
    | [] -> ""
    | named -> sprintf " Most come from %s." (String.concat ", " named)

/// How many distinct sources a file imports, and which of them lie outside the standard library.
type private Breadth =
    {
        Opened: int
        Dependencies: Set<string>
    }

/// Report how many sources a file draws from: as F# sibling-open scope sprawl when that explains the
/// count, otherwise as dependency breadth.
///
/// decision: sibling opens and dependency breadth are one finding, not two, because the opened
/// siblings are the breadth. Reporting both would score one cause twice.
let private breadthFinding
    (breadth: Breadth)
    (fSharpSiblingNamespace: (string * int) option)
    (coherence: CoherenceThresholds)
    : (Violation.Severity * string) option =
    let dependencyCount = breadth.Dependencies.Count

    let breadthSeverity =
        if dependencyCount > coherence.HighImportBreadthThreshold then
            Violation.High
        else
            Violation.Medium

    match fSharpSiblingNamespace with
    | Some(namespaceName, siblingCount) ->
        let severity =
            if siblingCount >= highSeverityMultiple * coherence.SiblingOpenThreshold then
                Violation.High
            else
                breadthSeverity

        Some(
            severity,
            sprintf
                "Import scope sprawl: %d modules are opened, including %d siblings beneath %s. This is a name-resolution risk: opened values can shadow one another and their origin is unclear. Prefer explicit qualified access or a small named module alias; do not split a cohesive file merely to reduce the count."
                breadth.Opened
                siblingCount
                namespaceName
        )
    | None when dependencyCount > coherence.ImportBreadthThreshold ->
        Some(
            breadthSeverity,
            sprintf
                "Import sprawl: %d distinct modules beyond the standard library create a broad dependency surface.%s This can mean the file has multiple responsibilities, or that one cohesive capability is exposed through too many sibling modules. Review repeated sibling imports first; introduce a focused facade only when those imports serve one capability, and don't split the file merely to reduce the count."
                dependencyCount
                (familyEvidence breadth.Dependencies)
        )
    | None -> None

/// Report every import-coherence signal that crosses its bar.
///
/// decision: member fan-out, scope pollution, and breadth are separate findings because they have
/// different causes and remedies, and each is anchored on the import that causes it. Reporting only
/// the first of them would hide the others until it is fixed.
let check
    (sites: CoherenceCollection.ImportSite list)
    (language: LanguageAdapter.LanguageAdapter)
    (positions: Position.PositionLookup)
    (coherence: CoherenceThresholds)
    : Violation.EnergyViolation list =
    let importSources = sites |> List.map _.Info.Source |> Set.ofList

    // decision: dependency breadth counts only sources outside the standard library. A script that
    // imports fifteen platform modules has chosen no coupling a reader must learn; the same count of
    // project or third-party modules has. Scope and fan-out signals still see every import.
    let breadth =
        {
            Opened = importSources.Count
            Dependencies = importSources |> Set.filter (language.IsStandardLibraryImport >> not)
        }

    let fSharpSiblingNamespace =
        if language.Id = FSharpLanguageId then
            mostOpenedFSharpSiblingNamespace importSources coherence.SiblingOpenThreshold
        else
            None

    [
        memberFanOutFinding sites (memberImportFanOutThreshold language.Id coherence) positions
        wildcardFinding sites positions
        breadthFinding breadth fSharpSiblingNamespace coherence
        |> Option.map (fun (severity, message) -> finding positions (List.tryHead sites) severity message)
    ]
    |> List.choose id
