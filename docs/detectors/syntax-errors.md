# Syntax errors (ESA018)

Reports a file that the parser could not read completely. It is not a code-quality rule: it tells you that the other rules analyzed an incomplete tree, so a short or empty list of findings for this file is not evidence that the code is clean.

## What it flags

One low-severity `syntax-error` finding per file, located at the first place the parser gave up or had to insert missing syntax.

```python
def area(width, height:      # syntax-error reported here
    return width * height
```

Without this finding, the function above is invisible to every other rule and the file reports nothing.

## What to do

- **The code is broken.** Fix the syntax and run the analyzer again. This is the common case for code that was just generated or half-edited.
- **The code compiles.** The bundled tree-sitter grammar does not support the construct. Suppress the finding with a reason, and consider reporting the construct:

  ```python
  # grammar gap: PEP 999 syntax, compiles on 3.15
  # esa-ignore-file: syntax-error
  ```

## Severity and exit code

The finding is always low severity, so it appears in every report format and adds one point to the file's score, but it does not change the CLI exit code on its own. Analysis is syntax-only and the grammars do not preprocess C++ macros or expand Rust macros, so a blocking severity would fail CI on valid code.

## Where it appears

- **CLI and SARIF export:** always, in every report format.
- **Editor:** not shown. A document is syntactically broken on most keystrokes, and the language's own tooling already marks the error.

## Configuration

None. The rule cannot be disabled, only suppressed per file or line with [`esa-ignore: syntax-error`](suppression.md).

## Known limitations

- Only the first damaged location is reported, not every parser error in the file.
- A grammar can recover from some invalid code without recording an error. No finding does not prove the file compiles.
