# Suppression (`esa-ignore`)

A comment directive for silencing a specific violation you've reviewed and decided to accept, without disabling the detector everywhere else. Also flags its own directives once they've gone stale.

## Syntax

```text
// esa-ignore
// esa-ignore: nesting
// esa-ignore: nesting, complexity
// esa-ignore-file
// esa-ignore-file: coherence
```

Works with any of the three comment markers (`//`, `#`, or Erlang's `%`, including `%%`) — the marker text is what matters, not the language's comment syntax.

- **Bare** `esa-ignore` suppresses every violation type on its line.
- **Typed** `esa-ignore: type1, type2` only suppresses the listed types (the same strings the CLI's JSON output uses: `nesting`, `complexity`, `cognitive`, `coherence`, `magic`, `parameters`, `inversion`, `primitive-obsession`, `match-opportunity`, `logical-control-flow`, `opaque-boolean`, `parse-dont-validate`, `error-shadowing`, `recovery-dominance`, `oversized-recovery-block`, `oversized-branch`, `syntax-error`).
- **`esa-ignore-file`** (bare or typed) can appear anywhere in the file and suppresses that type for the whole file — the only way to suppress `coherence`, which is a file-scoped finding rather than a line-scoped one.

## Placement

A directive suppresses violations on its own line. If it's the *only* thing on its line (nothing before the comment marker), it also covers the line directly below — so it can sit above a function signature or `if` header instead of getting crammed onto an already-long line:

```python
# esa-ignore: complexity
def reconcile_ledger(a, b, c, d, e, f, g, h):
    ...
```

A directive sharing a line with real code only covers that line:

```python
if very_deeply_nested_condition():  # esa-ignore: nesting
    ...
```

## Staying honest

Two situations produce their own low-severity `suppression` finding instead of silently doing nothing:

- **Unused directive** — the violation it named doesn't exist (anymore). Usually means the underlying issue was already fixed and the comment is now dead weight.
  A directive is not reported as unused when it names a rule that is switched off for the run (the editor's `enabled` settings, or the CLI's `--only`/`--disable`), since the run cannot tell whether it is still needed. The same holds for a bare `esa-ignore` while any rule is off.
- **Unknown type name** — a typo like `esa-ignore: nseting`. An unrecognized type never falls back to "suppress everything"; it matches nothing, which is what surfaces it as unused.

Both show up in the editor and in every CLI report format like any other finding, so a suppression can't quietly outlive the thing it was suppressing.

## Combining with other tools' suppression comments

`esa-ignore` looks for its own `#`/`//`/`%` marker anywhere on the line, so it composes fine alongside `ruff`/`pyright`/`eslint` directives as long as it gets its own leading marker — it doesn't need to be the only thing in the comment, and it won't interfere with another tool's directive parsing or vice versa:

```python
x = eval(y)  # noqa: S307  # esa-ignore: magic
foo: int = 1  # type: ignore[assignment]  # esa-ignore: magic
```

```typescript
doThing(true);  // eslint-disable-line no-restricted-syntax // esa-ignore: opaque-boolean
```

Tacking `esa-ignore` directly onto another tool's directive *without* its own marker does not work — `# noqa: E501 esa-ignore: parameters` is not recognized, since "esa-ignore" isn't preceded by a `#`/`//`/`%` of its own. Give it a marker of its own.
