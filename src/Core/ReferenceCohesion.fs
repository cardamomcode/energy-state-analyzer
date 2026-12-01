// # ReferenceCohesion
//
// Reference cohesion asks whether a set of functions use one another. Functions joined by calls form a
// group; a file whose functions mostly fall into one group is one unit factored into steps, whatever its
// types and names look like. Matching is by token text against the names defined in the same scope, so
// nothing is resolved and a same-named local also joins two functions. Coherence.fs uses the groups both
// to decide cohesion and to show a reader where an incoherent file comes apart.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.ReferenceCohesion

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Follow parent links to a group's representative index.
let rec private representative (parents: int[]) (index: int) : int =
    if parents.[index] = index then
        index
    else
        representative parents parents.[index]

/// Record, for each callable, the indices of the other callables its body names.
let private referencedIndices (callables: CallableView list) : int list list =
    let indexByName =
        callables
        |> List.indexed
        |> List.choose (fun (index, callable) -> callable.BindingName |> Option.map (fun name -> name, index))
        |> Map.ofList

    callables
    |> List.mapi (fun index callable ->
        nodeLeafTexts callable.Body
        |> List.distinct
        |> List.choose (fun token -> Map.tryFind token indexByName)
        |> List.filter ((<>) index))

/// Group callables that reference one another, directly or through others, largest group first.
/// Callables keep source order within a group; one that neither names nor is named by another stands
/// alone in a group of one.
///
/// decision: a reference in either direction joins two functions, because a helper and its caller are
/// one unit regardless of which is written first.
let referenceGroups (callables: CallableView list) : CallableView list list =
    let parents = Array.init callables.Length id

    referencedIndices callables
    |> List.iteri (fun index referenced ->
        for other in referenced do
            parents.[representative parents index] <- representative parents other)

    callables
    |> List.indexed
    |> List.groupBy (fun (index, _) -> representative parents index)
    |> List.map (fun (_, members) -> members |> List.map snd)
    |> List.sortByDescending List.length

/// The fraction of callables that belong to the largest group, or zero when there are none.
let largestGroupShare (groups: CallableView list list) : float =
    match groups with
    | [] -> 0.0
    | largest :: _ -> float largest.Length / float (groups |> List.sumBy List.length)
