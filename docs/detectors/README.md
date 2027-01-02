# Detectors

Each detector is documented in its own file: what it flags, an example, its configuration, and known limitations. The `ESA###` rule IDs below are stable public identifiers used by SARIF reports and VS Code Problems.

All fourteen detector categories run for C++. Coverage includes functions and methods, typed
declarators, classes and structs, inheritance, includes, literals and constants, boolean operators,
subscripts, `if`/loops/`try`/`catch`, ternaries, and branch-aware `switch` statements. Analysis is
syntax-only: preprocessing, include resolution, template instantiation, overload resolution, and
type checking remain the compiler's job.

Rust uses the same detector pipeline for functions, closures, typed parameters, literals, `use`
imports, `if`/loop/match complexity, nesting, and control-flow opportunities. Rust parsing is
syntax-only, so macro expansion and type resolution are not modeled. The code written inside a
macro is analyzed like the code around it when it is Rust, as in `result! { … }` or `assert!(…)`;
the handler of a `try! { … } with error => { … }` adds no branch of their own.
Parse-don't-validate
recognizes direct Rust `Result`/`Option` guard and match validators. Rust `Result`/`Option` propagation is not read as an error boundary, so the
oversized-block rule measures no block for it.

## Complexity and structure

- [ESA002: Cyclomatic complexity](cyclomatic-complexity.md), too many independent execution paths.
- [ESA003: Cognitive complexity](cognitive-complexity.md), too hard to read due to nesting.
- [ESA001: Excessive nesting](excessive-nesting.md), control-flow blocks nested too deep.
- [ESA007: Parameter explosion](parameter-explosion.md), functions with too many parameters.
- [ESA005: File coherence](file-coherence.md), files that have lost a single responsibility.
- [ESA005: God class](god-class.md), one type whose methods span too many unrelated domains (the class-level half of file coherence).
- [ESA019: Oversized block](oversized-block.md), a nested block that holds too many steps of its own: a match arm, an `if` branch, a loop body, a `try` body, a handler, or an anonymous function.

## Naming and literals

- [ESA006: Magic values](magic-values.md), unnamed numeric literals or strings at decision points.
  - [Magic numbers](magic-numbers.md), unnamed numeric literals.
  - [Magic strings](magic-strings.md), unnamed string literals at decision points.
- [ESA009: Primitive obsession](primitive-obsession.md), strings/numbers standing in for a real type, and boolean blindness.

## Function shape

- [ESA020: Impedance mismatch](impedance-mismatch.md), a function whose callers in one file all adapt to it in the same way, before the call or after it. Opt-in.

## Control-flow shape

- [ESA008: Inversion opportunities](inversion-opportunities.md), nested conditionals that could be guard clauses.
- [ESA010: Match opportunities](match-opportunities.md), if/elif chains that could be a match/switch.
- [ESA011: Logical operator as control flow](logical-operator-control-flow.md), an `if` hidden behind `&&`/`||`.
- [ESA015: Parse, don't validate](parse-dont-validate.md), checks whose successful return loses the checked property.
- [ESA012: Opaque boolean literal](opaque-boolean-literal.md), an unlabeled `true`/`false` at a call site.

## Analysis completeness

- [ESA018: Syntax errors](syntax-errors.md), a file the parser could not read completely, so its other findings may be missing.

## Suppression

- [ESA014: Suppression (`esa-ignore`)](suppression.md), silence a specific violation with a comment, without disabling the detector everywhere else.

See [Energy and Entropy](../energy-and-entropy.md) for the design philosophy behind why complexity and its arrangement are tracked as separate signals.
