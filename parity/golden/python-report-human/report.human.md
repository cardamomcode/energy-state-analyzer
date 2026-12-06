# Energy State Report

## Score legend

_Scores use the familiar [CVSS 0–10 severity bands](https://www.first.org/cvss/v3.1/specification-document#t5) to communicate the seriousness of analyzer findings. These are code complexity and maintainability scores, not security vulnerability scores._

| Score | Severity | Meaning and action | Cyclomatic/cognitive input |
| --- | --- | --- | --- |
| 0.0 | None | No violations found | — |
| 0.1–3.9 | Low | Relatively simple; keep changes small and verify behavior | 1–10 |
| 4.0–6.9 | Medium | Becoming harder to understand and test; simplify branching or nesting | 11–20 |
| 7.0–8.9 | High | Complex and difficult to verify; separate responsibilities and test decisions independently | 21–50 |
| 9.0–10.0 | Critical | Extremely complex; restructure into smaller, independently understandable and testable units | 50+ |

_Cyclomatic complexity describes independent control-flow paths; cognitive complexity estimates reading effort. The report applies the same numeric curve to both as a prioritization heuristic, not evidence that they measure equivalent effort. A file with no complexity violations instead gets a fixed score from its worst other finding (Low 2.0 / Medium 5.0 / High 7.5)._

**67 files scanned** — 33 with no findings, 34 flagged

## python/anonymous_callable_analysis.py — Critical (score 10.0)

- **Parameter count**: 3 findings (1 high, 2 medium) — a function with enough parameters that call sites are easy to get wrong.
- **Cognitive complexity**: 4 functions score 136, 66, 28, 21 (worst: 136) — score 10.0 (Critical): extremely complex; restructure into smaller, independently understandable and testable units.
- **Cyclomatic complexity**: 2 functions score 17, 12 (worst: 17) — score 6.0 (Medium): becoming harder to understand and test; simplify branching or nesting.

## python/coherence/wide_fan_out.py — High (score 7.5)

- **File coherence**: 1 finding (1 high) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/error_shadowing_recovery_heavy.py — High (score 7.5)

- **Broad Protected Scope**: 1 finding (1 high) — an overly broad protected try region.
- **Recovery Dominance**: 1 finding (1 medium) — recovery/cleanup policy that dominates a function.

## python/parameter_count.py — High (score 7.5)

- **Parameter count**: 2 findings (1 high, 1 medium) — a function with enough parameters that call sites are easy to get wrong.

## python/recovery_rules.py — High (score 7.5)

- **Broad Protected Scope**: 2 findings (1 high, 1 medium) — an overly broad protected try region.
- **Recovery Dominance**: 7 findings (3 high, 4 medium) — recovery/cleanup policy that dominates a function.
- **Oversized Recovery Block**: 10 findings (10 medium) — an individual handler or cleanup body exceeding the configured line limit.

## python/cognitive_complexity.py — High (score 7.4)

- **Inversion opportunities**: 2 findings (2 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.
- **Cognitive complexity**: 2 functions score 28, 21 (worst: 28) — score 7.4 (High): complex and difficult to verify; separate responsibilities and test decisions independently.
- **Nesting depth**: 5 findings (1 high, 4 medium) — control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once.

## python/nesting.py — High (score 7.4)

- **Inversion opportunities**: 3 findings (3 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.
- **Cognitive complexity**: 1 function scores 28 — score 7.4 (High): complex and difficult to verify; separate responsibilities and test decisions independently.
- **Nesting depth**: 5 findings (1 high, 4 medium) — control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once.

## python/cyclomatic_complexity.py — Medium (score 6.0)

- **Primitive obsession**: 2 findings (2 low) — adjacent same-typed values a caller could silently swap without the compiler noticing.
- **Match opportunities**: 2 findings (2 low) — an if/elif chain on one variable that would read more clearly as a match/switch.
- **Cognitive complexity**: 1 function scores 16 — score 5.7 (Medium): becoming harder to understand and test; simplify branching or nesting.
- **Cyclomatic complexity**: 2 functions score 17, 12 (worst: 17) — score 6.0 (Medium): becoming harder to understand and test; simplify branching or nesting.

## python/cognitive_rules.py — Medium (score 5.0)

- **Inversion opportunities**: 1 finding (1 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.

## python/coherence/absolute/__init__.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/active/__init__.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/entropy_dump.py — Medium (score 5.0)

- **Primitive obsession**: 3 findings (3 medium) — adjacent same-typed values a caller could silently swap without the compiler noticing.

## python/coherence/god_class.py — Medium (score 5.0)

- **Primitive obsession**: 2 findings (2 medium) — adjacent same-typed values a caller could silently swap without the compiler noticing.

## python/coherence/implicit/__init__.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/import_anchor.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/many_imports.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/member_fan_out.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/narrow_imports.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/overloads.py — Medium (score 5.0)

- **Parameter count**: 3 findings (3 medium) — a function with enough parameters that call sites are easy to get wrong.

## python/coherence/two_import_signals.py — Medium (score 5.0)

- **File coherence**: 2 findings (2 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/coherence/wildcard_import.py — Medium (score 5.0)

- **File coherence**: 1 finding (1 medium) — the file mixes too many responsibilities (too many functions/imports, or too many large functions) to read as one coherent unit.

## python/inversion.py — Medium (score 5.0)

- **Inversion opportunities**: 2 findings (2 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.

## python/inversion_feedback.py — Medium (score 5.0)

- **Inversion opportunities**: 6 findings (6 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.
- **Nesting depth**: 1 finding (1 medium) — control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once.

## python/parse_dont_validate.py — Medium (score 5.0)

- **Primitive obsession**: 9 findings (9 medium) — adjacent same-typed values a caller could silently swap without the compiler noticing.
- **Parse, don't validate**: 12 findings (12 low) — a checked property that is not preserved in the returned type.
- **Inversion opportunities**: 2 findings (2 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.

## python/primitive_obsession.py — Medium (score 5.0)

- **Primitive obsession**: 6 findings (4 medium, 2 low) — adjacent same-typed values a caller could silently swap without the compiler noticing.
- **Match opportunities**: 1 finding (1 low) — an if/elif chain on one variable that would read more clearly as a match/switch.

## python/recovery_boundaries.py — Medium (score 5.0)

- **Recovery Dominance**: 2 findings (2 medium) — recovery/cleanup policy that dominates a function.

## python/suppressions.py — Medium (score 5.0)

- **Inversion opportunities**: 5 findings (5 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.
- **Nesting depth**: 2 findings (2 medium) — control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once.
- **Suppression directives**: 4 findings (4 low) — an esa-ignore comment that names an unknown violation type, or no longer matches any violation.

## python/suppressions_file.py — Medium (score 5.0)

- **Inversion opportunities**: 2 findings (2 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.

## python/syntax_error.py — Medium (score 5.0)

- **Syntax errors**: 1 finding (1 low) — a file the parser could not read completely, so its other findings may be incomplete.
- **Inversion opportunities**: 1 finding (1 medium) — terminal conditionals or deep if-nesting that may be easier to read with guard clauses or a named operation.
- **Nesting depth**: 1 finding (1 medium) — control-flow blocks nested deep enough that a reader has to hold several levels of context in mind at once.

## python/flag_argument.py — Low (score 2.0)

- **Primitive obsession**: 3 findings (3 low) — adjacent same-typed values a caller could silently swap without the compiler noticing.

## python/logical_control_flow.py — Low (score 2.0)

- **Logical operator as control flow**: 2 findings (2 low) — &&/|| used to hide an if statement.

## python/magic_string.py — Low (score 2.0)

- **Primitive obsession**: 1 finding (1 low) — adjacent same-typed values a caller could silently swap without the compiler noticing.

## python/match_opportunity.py — Low (score 2.0)

- **Primitive obsession**: 1 finding (1 low) — adjacent same-typed values a caller could silently swap without the compiler noticing.
- **Match opportunities**: 1 finding (1 low) — an if/elif chain on one variable that would read more clearly as a match/switch.

## python/syntax_error_unrecovered.py — Low (score 2.0)

- **Syntax errors**: 1 finding (1 low) — a file the parser could not read completely, so its other findings may be incomplete.

## Total evaluation

**Repo score: 10.0 (Critical)** — driven by the worst file in the scan, `python/anonymous_callable_analysis.py` (extremely complex; restructure into smaller, independently understandable and testable units).

This is the _maximum_ file score, not an average across files — see the note at the top of this report for why an average would hide the file most worth fixing.

| Risk | Files |
| --- | --- |
| None | 33 |
| Low | 5 |
| Medium | 22 |
| High | 6 |
| Critical | 1 |

**143 total findings** (17 high, 93 medium, 33 low) — breadth of issues across the scan, independent of peak severity.
