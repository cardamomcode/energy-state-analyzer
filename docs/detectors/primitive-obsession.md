# Primitive Obsession

Flags strings, numbers, and booleans standing in for what should be a distinct, validated type. Independent sub-checks, all driven through the same per-language traversal.

## What it flags

**Parameter-swap risk.** Two adjacent parameters sharing the same unqualified primitive type (e.g. `lat: float, lon: float`) are indistinguishable at the call site: nothing stops a caller from passing them in the wrong order. Runs on Python, F#, TypeScript, Kotlin, C++, C#, and Rust. C++ pointer, reference, array, and function-declarator shapes remain part of the extracted type identity, so `int`, `int*`, and `int&` do not collide. In Rust a borrowed primitive is still one: `(a: &str, b: &str)` and `(a: &mut String, b: &mut String)` are flagged, while `(a: &str, b: String)` is not, because the two types differ.

In Python, a pair is suppressed only when *both* parameters are keyword-only (after a bare `*` or `*args` in the signature), since the signature itself then makes a positional call impossible. The Python message therefore suggests making both parameters keyword-only first, then a distinct type. Named-parameter naming is still a weaker mitigation than a distinct type (`NewType`, a dataclass, etc.), since nothing stops a future `**kwargs`-splat call from transposing the values by hand, but that gap isn't worth detecting. This suppression doesn't apply to TypeScript, Kotlin, or C++, which have no enforcing keyword-only boundary, or F#, whose named arguments are limited to member and constructor calls and do not prevent a positional call.

**Boolean blindness.** Two or more boolean parameters (`bool` in Python, F#, C++, and Rust; `boolean` in TypeScript; `Boolean` in Kotlin) anywhere in a signature, not just adjacent ones, are flagged separately from the swap-risk check above. `exportData(compress: bool, notify: bool, overwrite: bool)` reads the same at a positional call site regardless of which flag controls what, and so does `exportData(mode: bool, name: str, notify: bool)`: a non-boolean parameter between two booleans breaks swap-*adjacency*, but it does nothing to fix the blindness, since the domain still permits fewer combinations than the type system allows. A boolean is excluded from the count only when the language's keyword-only mechanism forces every call site to name it (e.g. Python's `*`/`*args` boundary). In Python the message first suggests making the booleans keyword-only (after a bare `*`), so every call names them. The type fix is a single named type covering the valid combinations (an enum, a discriminated union), not a distinct type per flag, since wrapping each boolean separately keeps the combinatorial explosion, only the swap risk goes away.

**Flag argument.** A signature's only positional boolean parameter is flagged (low) when a branch in the body tests it directly: `if verbose`, `if (!verbose)`, `if not verbose`, or a conditional expression such as `verbose ? a : b`. The caller is then choosing one of two behaviors with a value that says nothing at the call site. A boolean that is only stored, returned, or passed on (`widget.visible = visible`) is data and stays clean, which is what separates `setVisible(visible)` from `export(report, verbose)` without judging names. Runs on Python, F#, TypeScript, Kotlin, C++, C#, and Rust.

This is the declaration-side counterpart of the [opaque boolean literal](opaque-boolean-literal.md) call-site rule, which does not report a call's sole boolean argument. A declaration exists only for your own code, so a dependency's flag parameter is never reported, and one finding covers every call site. The suggested fix is two clearly named functions or the language's closed type (an enum, a union of literals, or atoms in Erlang) for the two modes. In Python the message first suggests making the parameter keyword-only (`def export(report: str, *, verbose: bool)`), which keeps one function and makes every call site name the flag; callers that pass it by position must be updated. Signatures with two or more booleans are left to the boolean-blindness check above. The parameter is matched by spelling, so a shadowing local is not resolved, and a compound condition such as `verbose && ready`, a `match`/`switch` on the flag, and a comparison such as `verbose == true` are not followed. A keyword-only Python boolean is not reported, since every call site names it. A function whose callers pass a computed value instead of a literal, such as a conditional combinator, can be a legitimate exception.

**Stringly-typed control flow.** A variable compared against 3 or more distinct string literals within one function is a de facto enum encoded as strings, with no exhaustiveness checking and no typo protection at the type level. Runs on Python, F#, TypeScript, Kotlin, and C++; Python additionally flags a variable checked against a literal tuple/list/set in one `in` expression, and F# additionally flags the idiomatic `match` on string-literal cases dispatching on one variable, since the two are the same de facto enum expressed in each language's dominant form. Inequality checks (`!=`, `<>`) don't count toward the distinct values, because excluding one value doesn't choose among the variable's states.

## Example

```python
def haversine(lat: float, lon: float, alt: float):
    # flagged: lat/lon and lon/alt are adjacent same-typed pairs a caller can swap
    ...

def export_data(compress: bool, notify: bool):
    # flagged (boolean blindness): export_data(True, False) doesn't say which flag is which
    ...

def export(report: str, verbose: bool):
    # flagged (flag argument): export(report, True) picks a code path with a bare boolean
    if verbose:
        ...

def handle(status: str):
    if status == "pending": ...
    elif status == "active": ...
    elif status == "closed": ...
    # flagged: 'status' compared against 3 distinct string literals
```

## Language-specific type advice

### Convert at the boundary

Keep primitives at the application or library boundary, not throughout the
domain. When data enters—from an HTTP request, CLI argument, configuration,
database row, or another library—validate it and construct the distinct domain
type immediately. When data leaves, explicitly serialize or unwrap that domain
type for the external contract.

This concentrates parsing, validation, and unavoidable casts in one place. The
rest of the domain API should accept and return `UserId`, `Quantity`, or
`Status`, rather than their underlying `int`, `number`, or `string`. Do not
repeatedly convert between primitive and domain types inside business logic:
that recreates the swap and invalid-value risks the distinct type is meant to
remove.

### Python: use `NewType` or a dataclass

`NewType` gives a static type checker a distinct type while retaining the
underlying value at runtime. It is the lightweight option for IDs and other
values whose invariant has already been established.

```python
from typing import NewType

UserId = NewType("UserId", int)
OrderId = NewType("OrderId", int)

def process_order(user_id: UserId, order_id: OrderId) -> None:
    ...

process_order(OrderId(5002), UserId(101))  # type error
```

Use a frozen dataclass when construction needs validation or the value carries
domain behavior. Use an `Enum` or `Literal` for a finite set of string states.

### F#: use single-case unions

Single-case discriminated unions make equal underlying primitives distinct at
compile time. Keep the case private when creation must validate an invariant.

```fsharp
type UserId = private UserId of int
type OrderId = private OrderId of int

module UserId =
    let create value =
        if value > 0 then Some(UserId value) else None

let processOrder (userId: UserId) (orderId: OrderId) =
    // ...
    ()
```

For stringly-typed control flow, prefer a discriminated union so pattern
matches are checked for exhaustiveness.

#### F# named-argument alternatives

Named arguments work for OO-style members and constructors, where they can
make the call order-independent:

```fsharp
calculator.Divide(denominator = 2.0, numerator = 10.0)
```

They do not work for ordinary `let`-bound functions, lambdas, or function
values: those use curried parameters and can be called positionally or
partially applied. For a standard function where call-site labels improve
readability, pass a record instead; its fields are explicit and
order-independent. A static member is another option when an OO-style API is
appropriate. Neither alternative replaces a single-case union when the values
need distinct types.

```fsharp
type DivideArgs = { Numerator: float; Denominator: float }

let divide args = args.Numerator / args.Denominator

let result = divide { Denominator = 2.0; Numerator = 10.0 }
```

### TypeScript: use branded types

TypeScript uses structural typing, so ordinary values with the same primitive
type are interchangeable: a `number` user ID and a `number` order ID can be
passed in either order. For lightweight, compile-time protection, use a
**branded type** (also called a nominal or opaque type). It is TypeScript's
closest equivalent to Python's `NewType` or an F# single-case union, and the
brand is erased from the emitted JavaScript.

```typescript
type Brand<Value, Name> = Value & { readonly __brand: Name };

type UserId = Brand<number, "UserId">;
type OrderId = Brand<number, "OrderId">;

const toUserId = (value: number): UserId => value as UserId;
const toOrderId = (value: number): OrderId => value as OrderId;

function processOrder(userId: UserId, orderId: OrderId): void {
    // ...
}

const userId = toUserId(101);
const orderId = toOrderId(5002);

processOrder(orderId, userId); // type error: OrderId is not assignable to UserId
processOrder(userId, orderId); // OK
```

The `toUserId` and `toOrderId` helpers above are assertions: use them only
after establishing the relevant invariant. At an input boundary, parse and
validate first. For example, Zod can validate a positive integer and return a
branded value in one step:

```typescript
import { z } from "zod";

const UserIdSchema = z.number().int().positive().brand<"UserId">();
type UserId = z.infer<typeof UserIdSchema>;

const userId = UserIdSchema.parse(input);
```

Use a value object instead when the domain needs behavior or invariants that
must remain enforced after construction. A class or object with a private
constructor can validate once and expose operations such as `add`; it costs an
allocation, unlike a brand.

| Approach | Runtime overhead | Validation | Best for |
| --- | --- | --- | --- |
| Branded type | None | Compile-time only | Lightweight, distinct primitive types |
| Schema-validated brand | Parsing cost | Input-boundary validation | Forms, API payloads, and other external data |
| Value object | Object allocation | Runtime invariant enforcement | Domain behavior and richer rules |

For a finite set of string states, use a string-literal union or an enum and
handle it with an exhaustive `switch`.

### Kotlin: use value classes

An `@JvmInline value class` gives a domain primitive a separate Kotlin type
without requiring a wrapper allocation in its usual representation. A private
constructor keeps validation at the creation boundary.

```kotlin
@JvmInline
value class UserId private constructor(val value: Int) {
    companion object {
        fun create(value: Int): UserId {
            require(value > 0)
            return UserId(value)
        }
    }
}

@JvmInline
value class OrderId(val value: Int)

fun processOrder(userId: UserId, orderId: OrderId) { /* ... */ }
```

Use an `enum class` or sealed hierarchy for a finite set of string-like
states; `when` can then be exhaustive.

### C++: use small value types

A small `struct` with an `explicit` constructor makes domain values distinct
and prevents accidental implicit conversion from the underlying primitive.

```cpp
struct UserId {
    explicit UserId(int value) : value(value) {}
    int value;
};

struct OrderId {
    explicit OrderId(int value) : value(value) {}
    int value;
};

void processOrder(UserId userId, OrderId orderId);
```

Put validation and operations on the value type when the invariant needs to be
enforced. Use `enum class` instead of string literals for a closed set of
states; unlike an unscoped enum, its values do not implicitly convert to
integers.

## References

- Martin Fowler, *[Refactoring: Improving the Design of Existing Code](https://martinfowler.com/books/refactoring.html)*, 2nd ed., “Primitive Obsession”.
- Microsoft Learn, [Parameters and Arguments (F#)](https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/parameters-and-arguments) — named arguments apply to methods, not `let`-bound functions, function values, or lambdas.
- Microsoft Learn, [Records (F#)](https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/records) and [Discriminated Unions (F#)](https://learn.microsoft.com/en-us/dotnet/fsharp/language-reference/discriminated-unions).
- Python documentation: [`NewType`](https://docs.python.org/3/library/typing.html#newtype), [`dataclasses`](https://docs.python.org/3/library/dataclasses.html), and [`enum`](https://docs.python.org/3/library/enum.html).
- TypeScript Handbook: [type compatibility](https://www.typescriptlang.org/docs/handbook/type-compatibility.html), [intersection types](https://www.typescriptlang.org/docs/handbook/2/objects.html#intersection-types), and [discriminated unions](https://www.typescriptlang.org/docs/handbook/2/narrowing.html#discriminated-unions). Brands are a conventional pattern composed from structural typing and intersections, not a built-in TypeScript feature.
- Kotlin documentation: [inline value classes](https://kotlinlang.org/docs/inline-classes.html), [enum classes](https://kotlinlang.org/docs/enum-classes.html), and [sealed classes and interfaces](https://kotlinlang.org/docs/sealed-classes.html).
- cppreference: [`explicit` specifier](https://en.cppreference.com/w/cpp/language/explicit) and [scoped enumerations](https://en.cppreference.com/w/cpp/language/enum).

## Known limitations

The `in (a, b, c)`-style membership check for stringly-typed control flow only runs on Python; F#'s grammar has no direct equivalent, TypeScript's idiom (`[...].includes(x)`) is a call expression rather than a comparison node, and common C++ container membership checks are library calls that require semantic resolution. Type aliases and macro-expanded declarations are not resolved.

In F#, `fun` lambda (closure) parameters are deliberately not checked for parameter-swap risk: the adapter excludes `fun` expressions and nested `let`-bindings from "function" detection to avoid misidentifying a nested bind as its own function, and that same boundary means a lambda's adjacent same-typed parameters (a common home for them) escape the check. This is a known trade-off, not a detector bug.
