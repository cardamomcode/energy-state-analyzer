# Magic Numbers

Flags numeric literals used outside of a named binding, an index/key position, or a default parameter value.

## What it flags

Numbers get no free pass for "looking like prose" the way strings do, so this stays broad: any numeric literal not covered by an exemption is a candidate. A literal is exempt when it's:

- In the configured allowlist (see below).
- Bound to a module-level (or explicitly-marked constant) name, e.g. `MAX_RETRIES = 5` at module scope, Kotlin's `const val`, or a C++ `const`/`constexpr` declaration or enumerator, or a Python `type` alias such as `type Arity4 = Literal[4]`. An inline `Literal[4]` annotation is still flagged; name the literal type with an alias. Only the members of `Literal[...]` are named: other numbers in an alias, such as the bound in `type Age = Annotated[int, Field(ge=18)]`, are still flagged.
- The value of an enum member, which the member already names: a member of a Python class whose base is `Enum`, `IntEnum`, `StrEnum`, `Flag`, `IntFlag`, or `ReprEnum`, a TypeScript, C#, F#, C++, or Rust enum member, or the constructor arguments of a Kotlin enum entry. Numbers in an enum's methods are still flagged. Python bases are matched by name, so a class deriving from a project's own enum base is not recognized.
- Used as an index or subscript key, e.g. `items[0]`.
- A default parameter value, e.g. `def f(retries=3):`.
- In a test file: a `test`/`tests` directory, or a file whose name starts or ends with `test` (e.g. `test_pricing.py`, `pricing_test.ts`, `PricingTest.kt`, `pricing.test.ts`). Rust also recognizes the plural `tests.rs` and `pricing_tests.rs`, plus inline test modules such as `#[cfg(test)] mod tests` within a production file. Other detectors still apply to tests, since tests should stay reasoned-about; this exemption applies to the magic-value and opaque-boolean detectors, since literal test inputs and expected values are inherently self-contained.

Negative literals are recognized by structural shape (a unary `-` immediately preceding the literal), so `-1` and `1` are both checked against the allowlist correctly.

A literal is read by its value, whatever its spelling: other radixes (`0x2A`, `0b101`, `0o17`, Erlang's `16#FF`), digit separators (`1_000`, C++'s `1'000`), and type suffixes (`10L`, `2.5f`, `10n`, `3j`). So `0x01` is the allowlisted `1`, and `0xFF` is reported like `255`. F# hexadecimal, octal, and binary literals are not read yet.

### Default allowlist policy

The default allowlist is `[0, 1, -1, 2]`. These are common structural idioms—such as an empty count, a first item, a not-found sentinel, a boolean-like increment, or a two-way choice—where replacing the literal with a named constant usually adds noise rather than clarifying intent.

This is a deliberate usability policy, not a universal definition of a magic number: static-analysis tools and teams choose different exceptions. Values outside this small set remain visible unless they are in an exempt context or a workspace adds them to the allowlist. Configure the allowlist when a domain has additional well-understood literals.

## Example

```python
def calculate_price(base, tier):
    if tier == 1:
        return base * 1.15   # flagged: 1.15 is a magic number
    return base * 1.05       # flagged: 1.05 is a magic number
```

```python
TAX_RATE_STANDARD = 1.05   # not flagged: module-level named constant
```

## Fix in each language

The finding names the language's own named constant: a module-level `UPPER_CASE` constant in
Python, a named `const` in TypeScript, a `const val` in Kotlin, a `constexpr` constant in C++, a
`const` or `static readonly` field in C#, a named `let` binding or `[<Literal>]` in F#, a
`-define` macro in Erlang, and a `const` item in Rust.

## Configuration

- `energyStateAnalyzer.magicNumber.enabled` (default `true`)
- `energyStateAnalyzer.magicNumber.allowlist` (default `[0, 1, -1, 2]`), additional values exempt from findings regardless of context. The built-in structural values remain exempt; add domain-specific literals here when their meaning is already clear to the team.

## Known limitations

C++ decimal literals that parse directly as numbers are checked. Hexadecimal/binary literals,
digit separators, and type suffixes such as `42ULL` or `3.0f` are currently skipped rather than
partially interpreted; values introduced through macro expansion are also invisible.
