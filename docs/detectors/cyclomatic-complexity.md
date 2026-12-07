# Cyclomatic Complexity

Counts independent paths through a function's control-flow graph and flags functions with
too many decisions under the configured thresholds. More independent paths increase the
work needed for structural testing, regardless of how deeply the decisions are nested.

## What it flags

Starting from a base of **1**, every decision point adds **+1**, no matter how deeply it's nested:

- `if` / `elif` / `while` / `for` / `except`/`catch` (including C++ range loops and `do`)
- `and` / `or` (a chain of the same operator still counts once per operator here, unlike cognitive complexity's chain merging)
- ternary (`a if cond else b`)
- `match`, `switch`, `when`, and Erlang `case`: one for all the flat arms together, one for each
  other arm, and one for the implicit unmatched path when there is no fallback (see
  [Arms that only hand over](#arms-that-only-hand-over))

A fallback is an arm that cannot fail: Python's `case _:` or a capture such as `case other:`,
Kotlin's `else ->`, C#'s `default:`, and F#'s `| _ ->` or a lowercase variable such as
`| other ->`. An arm with a guard (`case _ if ready:`, `| _ when ready ->`) can fail and is not a
fallback.

## Arms that only hand over

A `match` whose arms each name a case and hand over is a table written as syntax:

```rust
match rule {
    Rule::Nesting => "nesting",
    Rule::Magic => "magic",
    Rule::Coherence => describe(rule),
    // ... one line per rule
}
```

A reader checks it at a glance. Counting one path per arm would score it like that many nested
decisions, and the ways to lower such a score make the code worse: a map loses the compiler's
check that every case is handled, and splitting the table scatters it. So all the **flat** arms
of a dispatch count as one outcome together.

An arm is flat when all of these hold:

- **No guard.** The pattern alone selects it. `x if x > 3 =>`, `| X when ready ->`, and
  `case int n when n > 1:` are not flat. Neither is any entry of a Kotlin `when` without a
  subject or any clause of an Erlang `if`: those are conditions to evaluate, as in an `if` chain.
- **One step.** Its body is one expression, one `return`, or one statement, with or without a
  closing `break`. A local binding, a second statement, or a sequence is more than one step.
- **No work inside the step.** No decision this rule counts (`if`, a conditional expression, a
  loop, a nested `match`, `&&`/`||`, `try`), no anonymous function, and no block of several
  steps.

Calls, constructions, operators, pipelines, and field access are all allowed in the one step, so
`"ToInt64", _ -> toLong com ctx r false t args |> Some` is as flat as `A -> "a"`. A `case` label
without a body, which falls through to the next, is flat too.

Every other arm counts as one outcome each, and the decisions inside it are counted as usual. A
dispatch without a flat arm therefore scores exactly one per arm.

Formatting does not matter. An expression is one step however many lines it is broken over, and
a wrapper around one thing is read as that thing: `X => f(a)` and `X => { f(a) }` count the
same, and so do parentheses and F# `begin … end`.

### Why

- **It is what the count is for.** The number guides testing. A flat arm has nothing to test
  beyond "the right case leads to the right thing"; an arm with several steps does, and
  extracting it gives those steps a name and makes them a unit that can be tested by itself.
- **The finding then asks for the right change.** Moving an arm's work into a named function
  lowers the score. With one outcome per arm it would not: a dispatcher over 40 cases scores 40
  however well it is written.
- **It agrees with [match opportunity](match-opportunities.md).** That rule asks for an `if`/`else`
  chain over one value to become a `match`. The result should not be flagged again for having
  the arms it was asked to have.
- **McCabe allowed it.** His 1976 paper proposed the limit of 10 and accepted that it could be
  relaxed for a large `case` statement. A modern `match` is safer than the `case` he had in mind:
  where the language requires the arms to be exhaustive, the compiler checks that none is
  forgotten.

This departs from the strict count, in which a dispatch with *n* arms adds *n* − 1. A long table
is no longer flagged by this rule however many flat arms it has.

## Nested callables

A nested named or anonymous callable is scored separately, as its own violation, and is never
folded into the enclosing callable's count. This includes Python lambdas, F# function expressions,
TypeScript arrows and function expressions, Kotlin and C++ lambdas, C# lambdas and anonymous methods, and Rust closures.

Two functions with the same number of `if`s score the same whether those `if`s are sequential or nested five deep. This metric measures *independent control-flow paths*, rather than every possible execution.
[Cognitive complexity](cognitive-complexity.md) estimates reading effort through breaks in
linear flow and nesting. See [Energy and Entropy](../energy-and-entropy.md) for why the two are tracked separately.

## Example

```python
def classify(status, region, tier, flag):
    if status == "active":
        if region == "eu" and tier == "gold":
            pass
        elif region == "us" or flag:
            pass
    elif status == "pending":
        if tier == "silver":
            pass
    # ... continues for many more branches
```

Each `if`/`elif`/`and`/`or` above adds one to the count, on top of the base of 1.

## Interpreting the score

Cyclomatic complexity describes the size of a basis of independent control-flow paths.
It can guide structural testing, but does not supply a complete test count or establish
that all paths are feasible. A loop can produce many execution traces without increasing
the metric for each iteration. Input values, contracts, and interactions still need review.

When at least half of a flagged function's paths are in arms of a dispatch that do their own
work (the arms themselves, and the decisions inside them),
the finding says so:

> High cyclomatic complexity: 25. 17 of its paths are in branches of a match expression that do
> their own work. Keep the dispatch: move the work of each such branch into a named function, so
> that the branch only names its case and hands over.

The `match` is not the problem and removing it is not the goal. Replacing it with a map or
splitting it would lower the count and make the code worse. Extracting the work of each arm
lowers the count too, and it gives that work a name and a place to be tested.

Otherwise, when a function is flagged, simplify redundant conditions and separate independent
responsibilities into operations that can be understood and tested independently. Use the
reported hotspots to locate contributing decisions, then verify the affected branches and
boundary cases. Moving decisions into arbitrary helpers merely to lower the count leaves
the original reasoning burden in place.

The CLI human report maps complexity values onto the familiar CVSS 0.0–10.0 severity bands,
with guidance from keeping changes small at Low to restructuring extremely complex code
at Critical. This is the analyzer's complexity score, not a security vulnerability score
or proof that code is untestable. See [the human report](../cli.md#a-report-for-humans---report-human)
for its scale. Detector thresholds remain project-configurable; the report curve is fixed.

## Configuration

Set `cyclomaticComplexity.mediumThreshold` (default `10`) and
`cyclomaticComplexity.highThreshold` (default `15`) in
[`.esaconfig.json`](../configuration.md). The editor and CLI/CI use the same
project thresholds.

A progressive heatmap is also painted across a flagged function's body: each contributing line is shaded by how much it drives up the score relative to that function's own worst line, so you can see which branches to break apart first.

For C++, this is a syntax metric: preprocessor branches, macro-generated lambdas, and control flow
introduced by macro expansion are not counted.

## References

- Thomas J. McCabe, “[A Complexity Measure](https://doi.org/10.1109/TSE.1976.233837),” *IEEE Transactions on Software Engineering*, SE-2(4), 308–320 (1976).
- D. Wallace, A. H. Watson, and T. J. McCabe, [*Structured Testing: A Testing Methodology Using the Cyclomatic Complexity Metric*](https://www.nist.gov/publications/structured-testing-testing-methodology-using-cyclomatic-complexity-metric), NIST Special Publication 500-235 (1996).
