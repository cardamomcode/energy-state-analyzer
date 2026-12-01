// # ImportCoherence
//
// Import coherence distinguishes many dependency sources from the local vocabulary introduced by members,
// wildcards, or F# sibling opens. It chooses one strongest import signal per file and reports at the
// supplied position. Adapter-normalized imports preserve visibility kind and aliases; Kotlin uses its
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

/// How many distinct sources a file imports, and how many of them lie outside the standard library.
type private ImportCounts = { Opened: int; Dependencies: int }

/// Describe the selected import signal, prioritizing member fan-out, then wildcard
/// pollution, F# sibling opens, and overall source breadth.
let private importMessage
    (languageId: string)
    (hasWildcard: bool)
    (memberFanOut: (string * int) option)
    (fSharpSiblingNamespace: (string * int) option)
    (counts: ImportCounts)
    : string =
    match languageId, memberFanOut, fSharpSiblingNamespace with
    | _, Some(source, bindingCount), _ ->
        sprintf
            "Import member fan-out: %d declarations from %s enter this file's local vocabulary. This is a broad API surface even though it is one dependency; review whether it is an intentional composition boundary, otherwise depend on a smaller cohesive API. Do not replace explicit imports with a wildcard import."
            bindingCount
            source
    | _, _, _ when hasWildcard ->
        "Import scope pollution: a wildcard import makes an entire external scope available without qualification. Prefer explicit imports so symbol origins and collisions remain visible."
    | FSharpLanguageId, _, Some(namespaceName, siblingCount) ->
        sprintf
            "Import scope sprawl: %d modules are opened, including %d siblings beneath %s. This is a name-resolution risk: opened values can shadow one another and their origin is unclear. Prefer explicit qualified access or a small named module alias; do not split a cohesive file merely to reduce the count."
            counts.Opened
            siblingCount
            namespaceName
    | _ ->
        sprintf
            "Import sprawl: %d distinct modules beyond the standard library create a broad dependency surface. This can mean the file has multiple responsibilities, or that one cohesive capability is exposed through too many sibling modules. Review repeated sibling imports first; introduce a focused facade only when those imports serve one capability, and don't split the file merely to reduce the count."
            counts.Dependencies

/// Report the single worst import-coherence signal for a file, or None when nothing crosses a threshold.
///
/// decision: import breadth, member fan-out, and scope pollution are reported by one focused helper
/// so the whole-file traversal remains responsible only for collecting syntax facts. The signals share
/// an anchor and severity but need distinct messages because they imply different remediation.
let check
    (imports: LanguageAdapter.ImportInfo list)
    (firstImportNode: TreeSitter.Node option)
    (language: LanguageAdapter.LanguageAdapter)
    (positions: Position.PositionLookup)
    (coherence: CoherenceThresholds)
    : Violation.EnergyViolation option =
    let importSources = imports |> List.map _.Source |> Set.ofList

    // decision: dependency breadth counts only sources outside the standard library. A script that
    // imports fifteen platform modules has chosen no coupling a reader must learn; the same count of
    // project or third-party modules has. Scope and fan-out signals still see every import.
    let dependencyCount =
        importSources
        |> Set.filter (language.IsStandardLibraryImport >> not)
        |> Set.count

    let hasWildcard =
        imports
        |> List.exists (fun importInfo -> importInfo.Kind = LanguageAdapter.Wildcard)

    let fSharpSiblingNamespace =
        if language.Id = FSharpLanguageId then
            mostOpenedFSharpSiblingNamespace importSources coherence.SiblingOpenThreshold
        else
            None

    let memberFanOut =
        widestMemberImportFanOut imports (memberImportFanOutThreshold language.Id coherence)

    if
        dependencyCount <= coherence.ImportBreadthThreshold
        && not hasWildcard
        && Option.isNone memberFanOut
        && Option.isNone fSharpSiblingNamespace
    then
        None
    else
        let position =
            match firstImportNode with
            | Some node -> positions.toPosition (TreeSitter.nodeStartIndex node)
            | None -> { Line = 0; Column = 0 }

        let message =
            importMessage
                language.Id
                hasWildcard
                memberFanOut
                fSharpSiblingNamespace
                {
                    Opened = importSources.Count
                    Dependencies = dependencyCount
                }

        Some
            {
                Line = position.Line
                Column = position.Column
                Type = Violation.Coherence
                Severity =
                    if dependencyCount > coherence.HighImportBreadthThreshold then
                        Violation.High
                    else
                        Violation.Medium
                Message = message
                Hotspots = []
            }
