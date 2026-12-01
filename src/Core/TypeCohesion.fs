// # TypeCohesion
//
// Type cohesion measures reuse of textual domain-type names across callable signatures. Normalization
// excludes generic slots and non-domain shapes, then coverage decides whether diversity is measurable.
// With insufficient evidence callers can use naming; measured results report distinct types and a ratio
// verdict. Free functions are judged on domain types where enough of them name one, and a single type
// most functions touch makes a module cohesive; class methods keep the plain ratio. Wrapper generics and unresolved aliases remain limitations of this syntax-only approach.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.TypeCohesion

open System
open System.Collections.Generic
open System.Text.RegularExpressions

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

// Type side of the file-coherence detector.
//
// Whereas namingCohesion looks at function *names*, this measures cohesion as a type-*diversity*
// ratio across a set of functions: few distinct base types reused across many typed functions means
// one cohesive module; many unrelated types means sprawl. It is pure text analysis over the type
// annotations the LanguageAdapter already extracts, so it shares no tree-sitter state and is reused
// both by coherence's function-count check (typeCohesionResult) and by classRelatedness's type
// cross-reference signal (collectTypeSignals).

/// Base-type names that describe a value's shape rather than the domain a function works on.
///
/// decision: excluded outright rather than counted as a "domain type" — each of these names the *shape*
/// of a value (a callback, an absent/untyped result), not what a function operates on. Confirmed
/// necessary empirically: running this detector against a real F#-style Python module initially still
/// misfired because ~45% of its functions take a Callable callback alongside their real domain type —
/// left uncounted, Callable would have out-voted the actual dominant type (Iterable).
let private nonDomainBaseTypes =
    Set.ofList [ "Callable"; "Function"; "Any"; "None"; "Unit"; "void" ]

/// Base-type names every program uses, which say nothing about the domain a function works on.
///
/// decision: one shared list covers every language because the detector compares type names as text.
/// How the list is used is decided where free functions are scored.
let private builtInValueTypes =
    Set.ofList
        [
            "str"
            "string"
            "String"
            "std::string"
            "char"
            "Char"
            "bytes"
            "binary"
            "int"
            "Int"
            "integer"
            "long"
            "Long"
            "short"
            "byte"
            "uint"
            "bigint"
            "size_t"
            "int8"
            "int16"
            "int32"
            "int64"
            "uint8"
            "uint16"
            "uint32"
            "uint64"
            "i8"
            "i16"
            "i32"
            "i64"
            "i128"
            "isize"
            "u8"
            "u16"
            "u32"
            "u64"
            "u128"
            "usize"
            "float"
            "Float"
            "double"
            "Double"
            "decimal"
            "number"
            "f32"
            "f64"
            "bool"
            "Bool"
            "boolean"
            "Boolean"
            "unit"
            "obj"
            "object"
            "Object"
            "unknown"
            "never"
            "undefined"
            "null"
        ]

/// Recognize conventional single-letter generic slots that should not count as domain types.
let private singleUpperPattern = Regex("^[A-Z]$")
/// Recognize T-prefixed generic parameter names, including underscored and numbered forms.
let private genericTypeParameterPattern = Regex("^_?T([A-Z]\\w*|\\d*)$")

/// PEP-484/TS/Kotlin generic type-parameter naming conventions (bare `T`/`U`/`K`/`V`, or Python's
/// leading-underscore `_TSource`/`_TState`/`_T1` convention) — these name "the same generic slot", not
/// a concrete type, and are excluded for the same reason as NON_DOMAIN_BASE_TYPES above.
let private isTypeParameterName (name: string) : bool =
    singleUpperPattern.IsMatch(name) || genericTypeParameterPattern.IsMatch(name)

/// Strips generic type arguments from a raw type-text blob down to a comparable base type name, e.g.
/// "Iterable<T>" -> "Iterable", "Iterable[_TSource]" -> "Iterable". Returns null for shapes that aren't
/// a plain (possibly dotted/qualified) named type — function types ("(x: T) => U"), tuple types
/// ("int * string") — since those don't represent "this function operates on domain type X" and
/// guessing would produce noise rather than signal. Also returns null for NON_DOMAIN_BASE_TYPES and
/// type-parameter-shaped names.
///
/// known gap: wrapper generics (Optional[str], Dict[str, int]) normalize to their wrapper base
/// (Optional, Dict), not the wrapped domain type — same for F#'s postfix `int option` syntax, which has
/// no bracket at all and is rejected outright by the identifier check below. Left as a documented v1
/// limitation; unwrapping common wrappers per language would reopen the per-language special-casing
/// this shared, text-based helper is designed to avoid.
let baseTypeName (typeText: string) (brackets: GenericBrackets) : string option =
    let trimmed = typeText.Trim()

    if String.IsNullOrEmpty trimmed then
        None
    else
        let openIndex = trimmed.IndexOf(brackets.Open, System.StringComparison.Ordinal)
        // the head is everything before the first bracket — or the whole thing if there's no bracket.
        let head =
            if openIndex = -1 then
                trimmed.Trim()
            else
                trimmed.Substring(0, openIndex).Trim()

        // decision: accepts both dotted qualifiers (Python/TS/Kotlin) and C++ namespace qualifiers,
        // while requiring an identifier on both sides of every separator. Function types, tuples,
        // pointers, and stray punctuation still fail rather than becoming noisy domain signals.
        if not (Regex.IsMatch(head, "^[A-Za-z_][A-Za-z0-9_]*(?:(?:\\.|::)[A-Za-z_][A-Za-z0-9_]*)*$")) then
            None
        elif nonDomainBaseTypes.Contains head || isTypeParameterName head then
            None
        else
            Some head

/// Per-callable set of distinct base types touched across its typed parameters and return type. A
/// callable with no typed signals at all returns an empty set — that's "no data point", not "different
/// type", and is treated as such by typeCohesionResult below.
/// Collect the distinct base types a single callable touches across its typed parameters and return type.
///
/// decision: consumes adapter-normalized parameter nodes and return-type roots so anonymous callable
/// syntax and F# mutually recursive heads keep the same typed-coverage rules as named definitions.
let collectTypeSignals (callable: CallableView) (language: LanguageAdapter) : HashSet<string> =
    let types = HashSet<string>()

    for parameter in callable.Parameters do
        language.ExtractTypedParameter parameter
        |> Option.bind (fun typedParameter ->
            baseTypeName typedParameter.Type language.GenericBrackets
            |> Option.map (fun baseType -> types.Add(baseType) |> ignore))
        |> ignore

    language.ExtractReturnType callable.ReturnTypeRoot
    |> Option.bind (fun returnType ->
        baseTypeName returnType language.GenericBrackets
        |> Option.map (fun baseType -> types.Add(baseType) |> ignore))
    |> ignore

    types

/// A measured type-cohesion result: `Result` is the cohesion verdict (true = cohesive), `DistinctTypes`
/// is the number of distinct types counted, used by callers to report "spans N unrelated types", and
/// `Usage` lists those types with the number of callables touching each, most used first.
type MeasuredTypeCohesion =
    {
        Result: bool
        DistinctTypes: int
        Usage: (string * int) list
    }

/// Either insufficient annotated coverage for a verdict, or a measured diversity verdict with its distinct-
/// type count.
type TypeCohesionResult =
    // 'insufficient-data' when too few functions carry any type annotation to trust this signal at all
    // — callers should fall back to a naming-based heuristic instead of treating a handful of
    // coincidentally same-typed functions as proof of cohesion.
    | InsufficientData
    | Measured of MeasuredTypeCohesion

/// Maximum distinct-types-per-typed-function ratio and minimum fraction of callables with usable type
/// signals.
type TypeCohesionThresholds =
    {
        MaxDiversityRatio: float
        MinCoverage: float
    }

/// Thresholds for free functions: the shared ratio and coverage, plus the share of typed functions one
/// domain type must reach to carry the module on its own.
type FunctionCohesionThresholds =
    {
        Diversity: TypeCohesionThresholds
        DominantTypeShare: float
    }

/// Collect the base types one responsibility touches across every spelling of it.
///
/// decision: overloads of one function pool their types. `to_optional(Some)`, `to_optional(Nothing)`
/// and `to_optional(Option)` are one operation on one type family, and reading only the first
/// spelling hid the type the family is built around.
let private responsibilityTypes (language: LanguageAdapter) (spellings: CallableView list) : Set<string> =
    spellings
    |> List.collect (fun callable -> collectTypeSignals callable language |> Seq.toList)
    |> Set.ofList

/// Count how many of the given type sets contain each type, most used first, ties in name order.
let private usageOf (typeSets: Set<string> list) : (string * int) list =
    typeSets
    |> List.collect Set.toList
    |> List.countBy id
    |> List.sortBy (fun (name, count) -> -count, name)

/// Share of a list that another list makes up, zero for an empty whole.
let private shareOf (part: 'a list) (whole: 'b list) : float =
    if whole.IsEmpty then
        0.0
    else
        float part.Length / float whole.Length

/// Judge already-collected type sets by the plain ratio of distinct types to typed callables.
let private ratioVerdict (typeSets: Set<string> list) (maxDiversityRatio: float) : MeasuredTypeCohesion =
    let usage = usageOf typeSets

    {
        Result = shareOf usage typeSets <= maxDiversityRatio
        DistinctTypes = usage.Length
        Usage = usage
    }

/// Score the cohesion of callables that are each their own responsibility, such as a class's methods.
///
/// decision: measures cohesion as a type-*diversity* ratio (distinct base types / typed functions), not
/// "does one type dominate", because a module may reuse a small related vocabulary with no single type
/// in the majority (expression/collections/seq.py: Iterable/Seq/Iterator, 8 distinct types over 80
/// functions = 0.10).
let typeCohesionResult
    (callables: CallableView list)
    (language: LanguageAdapter)
    (thresholds: TypeCohesionThresholds)
    : TypeCohesionResult =
    let typed =
        callables
        |> List.map (fun callable -> collectTypeSignals callable language |> Set.ofSeq)
        |> List.filter (Set.isEmpty >> not)

    if shareOf typed callables < thresholds.MinCoverage then
        InsufficientData
    else
        Measured(ratioVerdict typed thresholds.MaxDiversityRatio)

/// Judge annotated type sets by their domain types alone: few domains per annotated function, or one
/// domain type that most annotated functions touch.
let private domainVerdict
    (annotated: Set<string> list)
    (thresholds: FunctionCohesionThresholds)
    : MeasuredTypeCohesion =
    let usage =
        annotated
        |> List.map (Set.filter (builtInValueTypes.Contains >> not))
        |> usageOf

    let dominant =
        usage
        |> List.truncate 1
        |> List.collect (fun (_, count) -> List.replicate count ())

    {
        Result =
            shareOf usage annotated <= thresholds.Diversity.MaxDiversityRatio
            || shareOf dominant annotated >= thresholds.DominantTypeShare
        DistinctTypes = usage.Length
        Usage = usage
    }

/// Score the cohesion of free functions, each given with every spelling of it.
///
/// decision: where enough functions name a domain type, only domain types are evidence. Diversity is
/// then domain types per annotated function, so a function over built-in values adds no domain.
/// Counting `string`, `int`, and `unit` as three domains made ordinary signatures look diverse.
///
/// decision: one domain type touched by most annotated functions makes the module cohesive, whatever
/// the ratio says. A module of operations on `Map` that also mentions keys, options, and iterators is
/// about `Map`; the supporting types are its vocabulary, not separate domains.
///
/// decision: where too few functions name a domain type, every type counts, built-in ones included.
/// That keeps a module of forty string functions cohesive and a file of unrelated helpers over
/// strings, bytes, numbers, and flags diverse, as both were before domain types were singled out.
let typeCohesionOfResponsibilities
    (responsibilities: CallableView list list)
    (language: LanguageAdapter)
    (thresholds: FunctionCohesionThresholds)
    : TypeCohesionResult =
    let annotated =
        responsibilities
        |> List.map (responsibilityTypes language)
        |> List.filter (Set.isEmpty >> not)

    let domainTyped =
        annotated |> List.filter (Set.exists (builtInValueTypes.Contains >> not))

    if shareOf annotated responsibilities < thresholds.Diversity.MinCoverage then
        InsufficientData
    elif shareOf domainTyped responsibilities < thresholds.Diversity.MinCoverage then
        Measured(ratioVerdict annotated thresholds.Diversity.MaxDiversityRatio)
    else
        Measured(domainVerdict annotated thresholds)
