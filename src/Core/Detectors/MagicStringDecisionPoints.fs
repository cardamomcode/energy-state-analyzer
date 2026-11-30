// # MagicStringDecisionPoints
//
// Decision-point placement answers one question for the magic-string detector: does this string literal
// sit where a typo silently changes control flow? It recognizes equality and inequality operands,
// membership values, subscript keys, `.get("key")` lookups, and match/switch case patterns, delegating
// grammar shapes to LanguageAdapter hooks. Counting, exemptions, and reporting stay in MagicString.fs.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.MagicStringDecisionPoints

open System.Text.RegularExpressions
open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Check whether a literal is either operand of an adapter-normalized equality at one of its three nearest
/// ancestors, accommodating wrapper nodes.
let private isEqualityComparisonOperand (language: LanguageAdapter) (node: Node) =
    // decision: checks up to the great-grandparent because adapters unwrap literal operands: F# wraps
    // them in `const`, and Rust's `Some("x")` nests them in a call's arguments. Node ids identify one
    // live tree node across JS wrappers, so a wider search cannot match an unrelated comparison.
    let parent = nodeParent node
    let grandparent = parent |> Option.bind nodeParent

    [ parent; grandparent; grandparent |> Option.bind nodeParent ]
    |> List.choose id
    |> List.exists (fun candidate ->
        language.GetEqualityComparisons candidate
        |> List.exists (fun comparison ->
            nodeId comparison.Left = nodeId node || nodeId comparison.Right = nodeId node))

/// Check whether the literal's text occurs in a membership comparison exposed at its grandparent.
let private isMembershipOperand (language: LanguageAdapter) (node: Node) (content: string) =
    nodeParent node
    |> Option.bind nodeParent
    |> Option.exists (fun container ->
        language.GetMembershipComparisons container
        |> List.exists (fun comparison -> List.contains content comparison.Values))

/// Recognize a literal inside a match/switch case pattern by climbing the adapter's pattern wrappers to the
/// arm, case, or clause that owns the pattern.
let private isCasePattern (syntax: CasePatternSyntax) (node: Node) =
    let rec climb child =
        match nodeParent child with
        | Some parent when List.contains (nodeType parent) syntax.Wrappers -> climb parent
        | Some parent -> syntax.IsPatternSlot parent child
        | None -> false

    climb node

/// Name the one receiver method whose string argument counts as a key lookup.
///
/// decision: only `get` counts; insert/remove/contains-style methods stay out because their names are
/// less uniformly map-specific across libraries, and each extra name widens false positives.
[<Literal>]
let private KeyLookupMethod = "get"

/// Accept identifier-like key spellings such as `type`, `content-type`, or `user.id`.
///
/// decision: a `get` call may also receive a URL, path, or prose (`client.get("https://…")`,
/// `axios.get("/api")`), so only spellings that read as a key count as key lookups.
let private isKeyLike (content: string) =
    Regex.IsMatch(content, "^[A-Za-z_][A-Za-z0-9_.-]*$")

/// Recognize a literal as the first argument of a receiver `get` call within the adapter's arity limit,
/// as in `map.get("key")`; free-function calls, later arguments, and calls carrying an argument kind the
/// adapter disqualifies never count.
let private isKeyLookupArgument (language: LanguageAdapter) (node: Node) (content: string) =
    language.KeyLookups
    |> Option.exists (fun syntax ->
        let item =
            match syntax.ArgumentItem with
            | Some itemType -> nodeParent node |> Option.filter (fun wrapper -> nodeType wrapper = itemType)
            | None -> Some node

        let argumentList =
            item
            |> Option.bind nodeParent
            |> Option.filter (fun list -> nodeType list = syntax.ArgumentList)

        match item, argumentList, argumentList |> Option.bind nodeParent with
        | Some item, Some list, Some call when nodeType call = syntax.Call ->
            let arguments =
                nodeNamedChildren list
                |> List.filter (fun argument -> language.NodeTypes.Comment <> Some(nodeType argument))

            isKeyLike content
            && arguments.Length <= syntax.MaxArguments
            && not (
                arguments
                |> List.exists (fun argument -> List.contains (nodeType argument) syntax.DisqualifyingArguments)
            )
            && (List.tryHead arguments
                |> Option.exists (fun first -> nodeId first = nodeId item))
            && syntax.MethodName call = Some KeyLookupMethod
        | _ -> false)

/// Recognize a literal directly inside an adapter-declared subscript node.
let private isKeyOrIndexPosition (language: LanguageAdapter) (node: Node) =
    nodeParent node
    |> Option.exists (fun parent -> List.contains (nodeType parent) language.SubscriptNodeTypes)

/// Check whether a string literal with the given unquoted content sits at any decision point: a comparison
/// operand, membership value, subscript key, `get` key argument, or case pattern.
let isDecisionPoint (language: LanguageAdapter) (node: Node) (content: string) =
    isEqualityComparisonOperand language node
    || isMembershipOperand language node content
    || isKeyOrIndexPosition language node
    || isCasePattern language.CasePatterns node
    || isKeyLookupArgument language node content
