# Magic Strings

Flags a string literal only where an unnamed one actually risks a silent typo, deliberately narrower in scope than [magic numbers](magic-numbers.md).

## What it flags

A string literal is a candidate only when it sits at a decision point:

- Compared with equality or inequality (`==`, `===`, F#'s `=`, `!=`, `!==`, `<>`, Erlang's `/=` and `=/=`).
- Checked for membership (Python's `x in (...)`).
- Used as a dict/object key or subscript index.
- Passed as the key to a map-style `.get(...)` method call: `config.get("region")` in Rust, TypeScript, and
  Kotlin, and `config.get("region")` or `config.get("region", default)` in Python. To keep false positives
  low, only a method named exactly `get` counts, the string must be its first argument, no other
  arguments may follow (except Python's positional default; a keyword or unpacked argument such as
  `timeout=5` rules the call out), and the string must read as a key (identifier-like text such as
  `type`, `content-type`, or `user.id`). URLs and paths (`client.get("https://…")`,
  `axios.get("/api")`), free functions like `get("x")`, and other methods (`insert`, `remove`) don't count.
- Used as a match/switch case pattern: Rust `match` arms, `if let`/`while let`, and `matches!` patterns,
  TypeScript and C# `switch` cases (including C# switch expressions and `is` patterns), Python
  `match`/`case`, Kotlin `when` entries, F# `match`/`function` rules, and Erlang `case` clauses. Literals nested in or-, tuple-,
  and constructor patterns such as `Some("a" | "b")` count; guards and arm results don't.

In Rust, a literal wrapped in a single-argument variant constructor is still a comparison operand, so
`kind == Some("analysis")` counts like `kind == "analysis"`. Lowercase calls such as `label("x")` stay
opaque because their argument isn't the compared value.

A message being logged, thrown, or returned isn't a decision point, so it's left alone entirely, as is a docstring. Any f-string, template literal, `.format()`, or `%`-formatted string is exempt too, since a placeholder is itself evidence the string isn't standing in for an enum value. A single-character string is also exempt (too short to plausibly carry hidden meaning). A string that names a type inside a Python type annotation is exempt as well: `Union[Node, "Tree[T]"]` names a type ahead of its definition and keys nothing. A value in an annotation still counts, such as the string of a `Literal["raw"]` nested in another type or the key in `Annotated[Db, Depends(settings["primary"])]`.

To cut single-use false positives further, a qualifying literal is only flagged once it recurs at a decision point at least `minDuplicates` times (default `2`) across the file, mirroring SonarSource's S1192 rule. Occurrences are counted by content, not spelling: in Python `"raw"`, `r"raw"`, `'raw'`, and `"""raw"""` are the same string, and so are `b"by"` and `b'by'`.

## Example

```python
def route(status):
    if status == "pending":     # 1st occurrence of "pending" at a decision point
        queue(status)
    if status == "pending":     # 2nd occurrence, now flagged: recurs >= minDuplicates times
        notify(status)
```

## Fix in each language

The finding names the language's own named constant: a module-level `UPPER_CASE` constant in
Python, a named `const` in TypeScript, a `const val` in Kotlin, a `constexpr` constant in C++, a
`const` or `static readonly` field in C#, a named `let` binding or `[<Literal>]` in F#, a
`-define` macro in Erlang, and a `const` item in Rust. For strings that form a fixed set, it also names the language's closed type: an `Enum` or `Literal` in Python, an enum in Rust, atoms named in a type specification in Erlang, and so on.

## Configuration

- `energyStateAnalyzer.magicString.enabled` (default `true`)
- `energyStateAnalyzer.magicString.minDuplicates` (default `2`)
- `energyStateAnalyzer.magicString.allowlist` (default `["", "utf-8", "__main__"]`)
- Test files and Rust inline test modules are exempt by default, including Rust
  `tests.rs` and `*_tests.rs`; use
  `energyStateAnalyzer.includeTestFiles` or CLI `--include-test-files` to include them.

## Known limitations

Rust macro arguments are unparsed token trees. `matches!` is read token by token (its pattern follows the
first top-level comma and ends at an `if` guard), but a guard's own comparison and other macros such as
`assert_eq!` aren't interpreted. C++ has no case pattern support because its `switch` labels can't be
strings. F#, C++, C#, and Erlang key lookups through `Map.tryFind`, `at()`, `maps:get`, or methods such as
`GetValueOrDefault` aren't modeled; C++ and C# subscripts and indexers are. A Rust key passed by
reference (`map.get(&"region")`) isn't recognized either, because the literal is no longer the argument
itself.

The comparison/membership/dict-key scan and the formatted-string exemption are fully implemented for Python, and partially for TypeScript (no `.includes()` membership support yet), F# (no dict/subscript node, no interpolated-string exemption), and C++ (equality and subscripts, but no semantic container-membership idiom). C++ raw string literals use a separate grammar node and encoded/prefixed literals are conservatively excluded. See the `LanguageAdapter` fields in `src/Core/LanguageAdapter.fs` for exactly what's modeled per language.

It also doesn't (yet) special-case enum-like keyword/default arguments (e.g. `mode="fast"`) as a lower-confidence decision point, only equality/inequality, membership, dict/index-key, `.get` key-lookup, and case-pattern positions count.
