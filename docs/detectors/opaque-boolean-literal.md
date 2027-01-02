# Opaque Boolean Literal

Flags a bare `true`/`false` passed positionally alongside other arguments, since a reader can't tell which argument is the flag or what it means without checking the callee's signature.

## What it flags

A boolean literal is reported when it is an unlabeled positional argument and the call has at least one
other argument: `process(order, true)`, `connect(host, true, false)`.

A boolean that is the call's only argument is not reported. `configure(true)` is still opaque, but
syntax cannot tell it from `setVisible(true)`, `Ok(true)`, or `Promise.resolve(true)`, where the callee
name or the wrapped value already says what the literal means. The callee is also often a dependency
the caller cannot change, and naming the argument makes pervasive calls such as C#'s
`ConfigureAwait(false)` worse rather than better. A flag parameter in your own code is a design
question for the function's declaration, not for each of its call sites;
[primitive obsession](primitive-obsession.md)'s flag-argument check reports it there.

Test files are exempt by default: assertions such as `assert_equal(actual, True)` intentionally
pass expected boolean values. Recognition follows the same test-directory and filename rules as
[magic numbers](magic-numbers.md). Enable `energyStateAnalyzer.includeTestFiles` in VS Code or pass
`--include-test-files` to the CLI to include these findings in tests.

Unlike [primitive obsession](primitive-obsession.md)'s parameter-swap check, this doesn't need a second boolean to be a problem: one opaque literal among other arguments is enough. It's suppressed when the boolean is labeled at the call site, whatever the language allows:

- A Python keyword argument: `process(order, retry=True)`.
- A TypeScript object-literal field: `process(order, { retry: true })`.
- F#'s named-argument syntax: `Processor.Run(order, retry = true)`.
- A Kotlin named argument: `process(order, retry = true)`.
- A C# named argument: `Process(order, retry: true)`.
- A C++ aggregate with a designated field: `process(order, Settings{.retry = true})`.

Unlike the primitive-obsession suppression, F#'s named args count here even though they're optional at the call site, since this rule is about reader comprehension at this specific call, not about preventing a future misuse. Deliberately conservative: only literal `true`/`false` are flagged, not bare `0`/`1`, to avoid noise on ordinary numeric arguments.

## Example

```python
process(order, True)            # flagged: what does True mean here?
process(order, retry=True)      # not flagged: labeled at the call site
configure(True)                 # not flagged: a sole argument
```

The preferred fix is usually splitting into two clearly named functions (`process_with_retry()`/`process_once()`) or an enum; naming the argument is an acceptable but weaker mitigation.

The message phrases its naming advice per language. C++, Rust, and Erlang have no named-argument
syntax, so their findings suggest a named constant, local, or variable instead. Boolean values
created by C++ macros are not visible without preprocessing, and Rust macro
arguments are read only when they are Rust expressions, which those of `json!({"key": true})` are not.
