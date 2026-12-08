# Oversized Block

ESA019 flags a nested block that holds too much work of its own. A block is one of:

- an arm of a `match`, `switch`, `when`, or Erlang `case`
- a branch of an `if`, with or without an alternative
- the body of a loop
- the `else` of a loop or of a Python `try`
- the protected body of a `try`
- a handler (`except`, `catch`, an F# handler rule)
- a cleanup body (`finally`, Erlang `after`)
- an anonymous function

A function reads as a sequence of steps, and a nested block is one of those steps that has grown
steps of its own. A long one hides what surrounds it: the other arms, the `else`, the handler of
a `try`, the end of a loop. It is a function in all but name, and it cannot be read, named, or
tested by itself.

The advice is always the same: keep the construct and move the work of the block into a named
function.

## Example

```fsharp
match expr with
| Fable.Value(kind, r) -> transformValue com ctx r kind |> resolved kind.Type
| Fable.Set(expr, kind, typ, value, range) ->
    let expr', stmts = transformSet com ctx range expr typ value kind
    match expr' with
    | Expression.NamedExpr({ Target = target; Value = value }) ->
        let nonLocals, ta, taForCast = ...
        // ... 30 more lines
    | _ -> stmts @ resolveExpr ctx expr.Type returnStrategy expr'
| Fable.Get(expr, kind, t, range) -> transformGet com ctx range t expr kind |> resolved t
```

The `Fable.Set` arm is flagged. Keep the `match` and give the arm's work a name, so the arm
reads like its neighbours:

```fsharp
| Fable.Set(expr, kind, typ, value, range) -> transformSetAsStatements com ctx range expr typ value kind
```

The same goes for a `try`. A handler is easiest to judge next to what it guards:

```python
try:
    receipt = ship(order)
except Failure as failure:
    recover(order, failure)
```

## How a block is measured

Size is counted in **steps**, not lines. A step is a statement, a binding, or an expression
evaluated for its result. Steps nested inside the block count too, at any depth: a block that
holds one `if` with forty statements in it is a large block.

- **Formatting does not matter.** An expression is one step however many lines it is broken
  over, and braces or parentheses around one expression add nothing.
- **A function defined inside a block is one step.** It is a unit of its own and is not looked
  into. An anonymous function is measured by itself, and what encloses it counts it as one step.
- **A dispatch is one step.** A `match` whose arms only name a case and hand over is a table,
  and it adds one step to the block it is in, however many arms it has. An arm that does its
  own work adds its steps.
- **Only the outermost oversized block is reported.** When oversized blocks sit inside one
  another in the same function, the outer one already includes the others, and extracting it is
  the first step either way.

As a rule of thumb a step is one line in Python and about one and a half in F#.

## What is left out

- **The dispatch itself.** A `match` with many arms is not a block; only an arm is measured.
  A long table of cases that each hand over is easy to read and is never reported.
- **A function body.** It is not nested in anything. Complexity, nesting, and file coherence
  measure functions.
- **A condition the inversion rule reports.** When an `if` without an alternative encloses most
  of its function, [Inversion](inversion-opportunities.md) advises a guard clause, which removes
  the block. Only that finding is given. With the inversion rule switched off, the block is
  measured like any other.
- **A Kotlin trailing lambda** (`buildString { … }`, `runBlocking { … }`, `items.forEach { … }`).
  It is how the language writes builders and scopes, where the block is the body of a function
  in all but syntax. A lambda passed inside the parentheses is measured.
- **An anonymous function in a test file.** Test frameworks take the body of a test as one
  (`it("…", () => { … })`, `test ("…", fun _ -> …)`), and a test is as long as its scenario.
- **An Erlang `try … of`.** Its success clauses continue the protected work, so the rule has no
  single protected body to measure.

## Relation to other rules

[Cyclomatic complexity](cyclomatic-complexity.md) counts the arms of a dispatch that do their own
work and advises extracting them, but only once the whole function is over its limit, and it
counts paths, not bulk. This rule points at the block itself, also in a function that is not
complex. [Match opportunity](match-opportunities.md) asks for a dispatch; this rule keeps its
arms short.

## Replaced rules

This rule replaces three rules about `try` constructs:

| Retired rule | Id | It measured | Now |
| --- | --- | --- | --- |
| Broad Protected Scope (`error-shadowing`) | ESA013 | the protected body's share of the function | the protected body is a block |
| Recovery Dominance (`recovery-dominance`) | ESA016 | the handlers' share of the function | each handler is a block |
| Oversized Recovery Block (`oversized-recovery-block`) | ESA017 | the lines of one handler | each handler and cleanup body is a block |

A share of a function is hard to check by eye, and it let a long `try` body pass in a long
function. A count of steps against a limit is the same measure for every block.

What changes for a project that used the old rules:

- A small function that is mostly `try` or mostly recovery is no longer reported.
- A long protected body is reported whatever its share of the function.
- The `errorShadowing` section of `.esaconfig.json` is no longer read and is rejected as an
  unknown key. Use `oversizedBlock`.
- The editor settings `errorShadowing.enabled`, `recoveryDominance.enabled`, and
  `oversizedRecoveryBlock.enabled` are gone. Use `oversizedBlock.enabled`.
- The three names are no longer accepted by `--only` and `--disable`.
- An existing `esa-ignore: error-shadowing`, `recovery-dominance`, or `oversized-recovery-block`
  comment keeps working: each name suppresses `oversized-block`. Where the new rule has no
  finding, such a comment is reported as an unused `esa-ignore`; remove it.
- The ids ESA013, ESA016, and ESA017 are retired and are not given to another rule.

## Configuration

Set the thresholds in [`.esaconfig.json`](../configuration.md):

```json
{
  "oversizedBlock": { "lowThreshold": 10, "mediumThreshold": 15, "highThreshold": 25 }
}
```

A key left out keeps its default, so raise all three together: a `lowThreshold` above the default
`mediumThreshold` of 15 leaves no low tier.

A block is reported when it has more steps than `lowThreshold`, at medium energy above
`mediumThreshold`, and at high energy above `highThreshold`. A low finding is a hint: the CLI's
`--fail-on` starts at medium by default.

VS Code's `energyStateAnalyzer.oversizedBlock.enabled` defaults to `true`. Use a reasoned
`esa-ignore: oversized-block` at the block for a deliberate exception.

## Known limitations

The rule reads syntax. It cannot tell which steps of a protected body can fail, or whether a
long handler is essential. Resource scopes (`with`, `using`) and F# computation expressions are
not measured as blocks.

## References

- Martin Fowler, *Refactoring* (2nd ed., 2018), "Decompose Conditional": extract the condition
  and each branch into its own function, to separate the switching logic from what happens in
  each branch.
- Robert C. Martin, *Clean Code* (2008), ch. 3, "Blocks and Indenting": the blocks within `if`,
  `else`, and `while` statements should be short, and are best a function call.
- SonarSource rule [S1151](https://rules.sonarsource.com/csharp/RSPEC-1151/), "switch case
  clauses should not have too many lines of code", the same idea for `switch` alone.
