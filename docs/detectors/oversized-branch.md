# Oversized Branch

ESA019 flags a branch that holds too much work of its own. A branch is one of:

- an arm of a `match`, `switch`, `when`, or Erlang `case`
- a branch of an `if` that has an alternative (`else`, `elif`, `else if`)
- an anonymous function

A branch is one of several alternatives, and the point of writing them together is to see them
together. A long branch pushes its siblings out of sight, and it is a function in all but name:
it cannot be read, named, or tested by itself.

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

The `Fable.Set` arm is flagged. The advice is to keep the `match` and move the arm's work into a
named function, so the arm reads like its neighbours:

```fsharp
| Fable.Set(expr, kind, typ, value, range) -> transformSetAsStatements com ctx range expr typ value kind
```

## How a branch is measured

Size is counted in **steps**, not lines. A step is a statement, a binding, or an expression
evaluated for its result. Steps nested inside the branch count too, at any depth: a branch that
holds one `if` with forty statements in it is a large branch.

- **Formatting does not matter.** An expression is one step however many lines it is broken
  over, and braces or parentheses around one expression add nothing.
- **A function defined inside a branch is one step.** It is a unit of its own and is not looked
  into. An anonymous function is measured by itself, and what encloses it counts it as one step.
- **Only the outermost oversized branch is reported.** When oversized branches sit inside one
  another in the same function, the outer one already includes the others, and extracting it is
  the first step either way.

As a rule of thumb a step is one line in Python and about one and a half in F#.

## What is left out

- **An `if` without an alternative.** [Inversion](inversion-opportunities.md) covers it, and its
  advice is a guard clause.
- **A loop body.** It is the whole content of the loop and not one of several alternatives.
- **A Kotlin trailing lambda** (`items.forEach { … }`). It reads as the body of what is called,
  like the block of a loop. A lambda passed inside the parentheses is measured.
- **An anonymous function in a test file.** Test frameworks take the body of a test as one
  (`it("…", () => { … })`, `test ("…", fun _ -> …)`), and a test is as long as its scenario.
- **Handlers and cleanup bodies.** [Oversized Recovery Block](oversized-recovery-block.md)
  limits those.

## Relation to other rules

[Cyclomatic complexity](cyclomatic-complexity.md) counts the arms of a dispatch that do their own
work and advises extracting them, but only once the whole function is over its limit, and it
counts paths, not bulk. This rule points at the branch itself, also in a function that is not
complex. [Match opportunity](match-opportunities.md) asks for a dispatch; this rule keeps its
arms short.

## Configuration

Set the thresholds in [`.esaconfig.json`](../configuration.md):

```json
{
  "oversizedBranch": { "lowThreshold": 10, "mediumThreshold": 15, "highThreshold": 25 }
}
```

A branch is reported when it has more steps than `lowThreshold`, at medium energy above
`mediumThreshold`, and at high energy above `highThreshold`. A low finding is a hint: the CLI's
`--fail-on` starts at medium by default.

VS Code's `energyStateAnalyzer.oversizedBranch.enabled` defaults to `true`. Use a reasoned
`esa-ignore: oversized-branch` at the branch for a deliberate exception.

## References

- Martin Fowler, *Refactoring* (2nd ed., 2018), "Decompose Conditional": extract the condition
  and each branch into its own function, to separate the switching logic from what happens in
  each branch.
- Robert C. Martin, *Clean Code* (2008), ch. 3, "Blocks and Indenting": the blocks within `if`,
  `else`, and `while` statements should be short, and are best a function call.
- SonarSource rule [S1151](https://rules.sonarsource.com/csharp/RSPEC-1151/), "switch case
  clauses should not have too many lines of code", the same idea for `switch` alone.
