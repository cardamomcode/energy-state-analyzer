# File Coherence

Flags files that have lost a single responsibility, the "utils/helpers sprawl" pattern, along four independent signals.

## What it flags

**Test files are judged on their imports only.** A file in a `test` or `tests` directory, or whose name starts or ends with `test`, is exempt from function-count sprawl, large-function sprawl, class relatedness, and the god-class check. Many long test functions, a helper class beside a test class, and a test class with many methods are how tests are written. Import breadth, member fan-out, and scope pollution still apply.

Rust `impl` blocks group their methods for this check. Separate `impl` blocks are assessed as
separate scopes; trait relationships and methods produced by macros are not resolved.
For class relatedness an `impl` block is read together with the declarations of the type it
implements, when the same module of the file declares it: every `struct`, `enum`, or `union` of
that name, and a type alias with the type it stands for. Generic arguments, references, and
pointers are looked through, so `impl<T> Group<T>` and `impl Show for &Group` are both `Group`. A
type named in a field or a variant therefore relates two types, as a field does in the other
languages. Only type names count: a variant or a field spelled like a type relates nothing, nor
does the last name of a path such as `std::io::Error`, and a field written with an alias holds
the type the alias stands for. A type written with a path (`impl wire::Socket`), or a trait
implemented for a type the module does not declare (`impl Show for Vec<u8>`), is not the file's
own: its block is named as written, and a field of that type relates nothing. A block without a
trait is always the file's own type, also when a macro declares the type; a macro-declared type
with only trait blocks is not recognized. A type that has no `impl` block is not a class.

**Class methods are grouped by their enclosing class, not counted as free-standing functions.** Every signal below that operates on "functions" (function-count sprawl and its type-cohesion check) only ever sees module-level, free-standing functions — a class's methods are excluded and evaluated instead by the class-relatedness check further down. This matters for OOP-style files (Python/TypeScript/Kotlin/C++/C#; F# has no class construct this detector models): without it, a file of two small, tightly related classes with 15 methods total between them reads exactly like 15 unrelated free-standing functions, and the type-cohesion signal — which only sees each method's own explicitly-annotated parameter/return types, not the fact that the method belongs to one of only two classes — misreads the handful of incidental types (mostly the classes' own names, showing up in constructors and factory-style methods) as "unrelated types" sprawl. A class's *own* method count and responsibility are judged separately by the god-class check further down — see [God class](god-class.md), which flags one type whose methods span too many unrelated domains rather than counting classes or free-standing functions.

**Directly bound anonymous callables follow the same responsibility boundaries.** An anonymous callable assigned directly to a module-level name counts as a free-standing function. One assigned directly to a class member counts as a method in languages whose classes this detector models. Function-local callable variables, returned closures, and inline callbacks do not add file or class responsibilities; their enclosing callable already represents that implementation boundary. Binding names feed the naming-cohesion heuristic, and explicit anonymous-callable parameter types feed type cohesion under the same coverage requirement as named functions. A named function defined inside another function or method is treated the same way: it is the enclosing callable's implementation detail and adds no file or class responsibility. A class defined inside another class owns its own methods; they are not counted toward the outer class. Recognition is intentionally syntax-only: aliases and assignments through intermediate expressions are not resolved. C# has no modeled module-level anonymous-callable binding form, and F# class members remain outside class-relatedness because the detector does not model an F# class construct.

**Function-count sprawl.** A file with more than 12 functions is flagged (medium; high past 15). The threshold drops to 8 if the filename itself contains `util`, `helper`, or `common`, treating the name as a proxy for "already known to be a grab-bag." These three bars (`genericFunctionCount`/`highFunctionCount`/`utilsFileFunctionCount`) are all configurable — see [Configuration](#configuration). The violation message deliberately steers away from "just split this file" — since the detector only sees one file, it can't tell whether a split would land the code in an existing cohesive module or just distribute the same coupling across new files with more imports wiring them back together.

Free functions that share a name count once. Python `@overload` stubs beside their implementation, C++ overloads, Erlang arities, and the two branches of a conditional-compilation block are one responsibility written several times. The large-function check still sees every definition.

F# and Rust functions are judged per named module. A nested F# `module Name =` or an inline Rust `mod name { … }` is a grouping the author already made, so its functions are counted together and apart from the rest of the file, and same-named functions merge only within one module. The module with the most functions speaks for the file, so a file still yields at most one function-count finding; its message says "in one module" instead of "in one file". Other languages' namespace constructs are not modeled this way. Judging per module can also surface a finding: a module that is a grab-bag on its own is reported even when the file as a whole would have passed.

Rust inline test code is judged the way a test file is. Functions and types inside a `mod tests`, a `#[cfg(test)]` module, or marked `#[test]` or `#[cfg(test)]` do not contribute to function-count sprawl, large-function sprawl, class relatedness, or the god-class check. Imports inside an inline test module are not part of the production file's dependency surface: they are judged as their own group, and `use super::*` there is not reported as scope pollution, because that is how a test module reaches the code it tests. The per-function detectors still analyze every test function.

A file is exempted from this check regardless of count if any of three independent cohesion signals says otherwise (unless the filename already admits to being utils/helper/common, which overrides them all):

- *Reference cohesion*: most of its functions reference one another, directly or through others (at least the `singleDomainNameShare` fraction, 70% by default, belong to one connected group). A helper and its caller are one unit whatever their names and types, so this is checked first and outranks type diversity. Matching is by token text against the names defined in the same scope; nothing is resolved, so a same-named local also joins two functions.

- *Naming cohesion*: most of its functions share a leading name word (e.g. `extractFoo`/`extractBar`/`extractBaz`, at least a 70% share by default) — one coherent domain broken into small steps, not a grab-bag.
- *Type cohesion*: among the file's annotated functions (those with at least one typed parameter or return-type annotation), either of two things holds. The ratio of distinct domain types to annotated functions is at or below 0.4 by default; this catches an F#-style module exposing one verb per operation (`map`/`filter`/`fold`/`zip`/`scan`/...), which shares no name prefix but reuses a small family of related types (`expression/collections/seq.py`: `Iterable`/`Seq`/`Iterator`). Or one domain type is touched by most annotated functions (at least the `singleDomainNameShare` fraction, 70% by default); a module of operations on `Map` that also mentions keys, options, and iterators is about `Map`, and the supporting types are its vocabulary. Type cohesion is checked before naming; the naming heuristic is only consulted when fewer than half the file's functions carry any type annotation, by default.

  Built-in value types (`string`, `int`, `bool`, `unit`, `obj`, and their spellings in other languages) are not domain types. A function annotated only with them is still annotated, but adds no domain. Where fewer than half the functions name any domain type, there is too little to go on, so every type counts, built-in ones included: a module of forty string functions stays cohesive, and a file of unrelated helpers over strings, bytes, numbers, and flags is still diverse.

  Overloads of one function pool their types, so `to_optional(Some)`, `to_optional(Nothing)`, and `to_optional(Option)` count as one function that touches all three.

If a file is still going to be flagged and its type signal is confidently measured as *diverse* (real type coverage, no shared type family), that's treated as authoritative over naming — a consistent naming convention (`parse_date`/`parse_json`/`parse_csv`) touching unrelated types is still a real entropy dump — and produces a distinct, stronger message naming how many unrelated types the file spans. This is only ever evaluated at the same 8/12 function-count thresholds as everything else above, not an earlier one: a lower threshold was tried and rejected after it produced a real false positive on this project's own `coherence.ts` (a handful of purpose-cohesive helper functions using a few different supporting types, not a grab-bag) — type diversity alone isn't a reliable enough signal below ~12 functions to tell the two apart.

The finding names its evidence: the groups of functions that reference one another (the two largest, by name) and how many stand alone, plus the most-used types when type diversity was measured. High severity needs positive evidence of a grab-bag — measured type diversity, or a filename that admits it — together with a count past `highFunctionCount`. A count past the bar with no shared name word is only an absence of evidence for cohesion and stays medium however large it is.

**Large-function sprawl.** Counted independently of the check above, on the theory that a module with 30 small functions is fine but one with 6 sprawling ones isn't. A file with more than 5 functions exceeding 20 lines of code is flagged (medium; high past 7.5 large functions). Only lines that carry code count: blank lines, comments, and documentation strings such as Python docstrings do not, so documenting a short function never makes it large. Named functions and directly bound module/class callables participate; function-local and inline callables do not. The message names the three longest functions with their line counts. This gates on large-function count rather than raw function count so that languages like F#, which idiomatically have many small functions per module, aren't penalized just for having a lot of them.

**Dependency breadth.** A file drawing from more than 10 distinct modules/packages outside the standard library is flagged (medium; high past 15). Standard-library sources are left out because they are the platform every file stands on, not coupling the project chose: the Python standard library, Node.js built-ins, `System.*` and the F# core library, `kotlin.*`/`java.*`/`javax.*`, Rust's `std`/`core`/`alloc`, C++ standard headers, and Erlang's `kernel`/`stdlib` includes. Recognition reads the import text only, so a local module that shadows a standard name is read as the standard one. Member fan-out and scope pollution still see every import. Counts distinct import *sources*, not raw import lines/symbols, since that measures independent dependencies rather than syntax: TS and Python can bundle several bindings in one statement, while Kotlin commonly imports one declaration per line. C++ headers participate only in this signal.

The count is a dependency-surface signal, not proof that the file has multiple responsibilities. A cohesive cross-cutting test or composition root can legitimately use many dependencies, especially when one capability is exposed through several sibling modules. In that case, first consider a focused facade or qualified access through the common parent; do not split the file solely to reduce the count. A facade is appropriate only when its exports form a coherent capability — a catch-all re-export module just hides genuine coupling.

Recognized facade re-exports do not contribute to import breadth, member fan-out, or import scope pollution. Rust visibility-marked `pub use` declarations count as re-exports in declarative module facades; private `use` declarations and public uses alongside implementation work still count in `mod.rs`. Python relative `from` imports count as re-exports in an import-only `__init__.py` only when every binding appears in a static `__all__` or uses a same-name alias (`from .part import Name as Name`). Plain imports remain dependencies because tools using [mypy's `--no-implicit-reexport`](https://mypy.readthedocs.io/en/stable/command_line.html#cmdoption-mypy-no-implicit-reexport) do not treat them as public exports. Absolute imports and initializers with executable work still count. TypeScript `export … from` declarations are already outside the import count, and an `import` followed by `export { … }` is treated as a re-export when every imported binding is exported and the file contains only imports and re-export statements. This syntax-level distinction does not establish that a public facade is cohesive or cheap to load; [Vite's barrel guidance](https://vite.dev/guide/performance#avoid-barrel-files) describes costs that depend on the consumer and its tooling.

TypeScript `import type { … } from "…"` statements count toward import breadth and member fan-out by default.
Compilation erases them, but the names they bring still enter the file's vocabulary, so a reader has to know those modules too.
A project whose own lint already caps runtime imports can set `coherence.countTypeOnlyImports` to `false` so the two counts agree.
Only the statement-level `type` keyword is left out: an import whose specifiers are each marked `type` (`import { type A } from "…"`) still loads the module under `verbatimModuleSyntax`, so it always counts.

**Import member fan-out.** Ten or more explicitly imported declarations from one source are flagged, even when that source counts as only one dependency. Kotlin uses a fixed threshold of 30 because one-declaration-per-import syntax is idiomatic for large external APIs. The configurable threshold applies to other languages. This signal can also arise from Python `from` imports or TypeScript named imports. Each imported name counts once per source, so a function-local import repeated in several functions adds nothing. A nested Rust `use` tree is attributed to the modules that supply each name: `use a::{b::{X, Y}, c::Z}` counts two names from `a::b` and one from `a::c`, while dependency breadth still counts the tree's root `a` once. The message asks whether the file is an intentional composition boundary; it does not prescribe a split or a wildcard import.

**Each import signal is its own finding, anchored on the import that causes it.** Member fan-out sits on the first import drawing from the widest module and is high at twice its threshold. Scope pollution sits on the first wildcard import and names the scopes opened. Dependency breadth and F# scope sprawl sit on the first import in the file; they are one finding, because the opened siblings are the breadth. A breadth message names the parent modules that supply two or more of the dependencies. F# scope sprawl is high at twice `siblingOpenThreshold` or past `highImportBreadthThreshold`.

**Import scope pollution.** A wildcard import is flagged directly because it makes an external scope available without qualification. For F# specifically, the detector also reports **Import scope sprawl** when seven or more opened modules share a parent namespace: `open` brings each module's values into lexical scope, so names can shadow one another and an unqualified reference obscures its origin. Prefer qualified access (for example, `Energy.Languages.Python.pythonLanguageAdapter`) or a small named module alias. C++ `#include` does not have this meaning; `using namespace` is its corresponding scope construct and is outside this detector's current grammar coverage.

**Class relatedness (Python/TypeScript/Kotlin/C++/C#).** A file containing 2 or more classes or structs is flagged when those types split into multiple families with nothing connecting them — no shared inheritance, no method signature or body referencing another type in the file, and no shared naming affix. Unlike the checks above, there's no minimum class count before this can fire: a class or struct is already a much stronger unit of cohesion than a single function (a whole type, not one operation), so even 2 completely unrelated types are worth flagging.

Two classes are linked into the same family by any of:

- *Direct inheritance* - one class's base name is the other's own name.
- *Shared base* - both classes extend/implement the same name, even one not defined in this file at all (e.g. a whole `exceptions.py`-style file of classes that all extend `Exception` but never reference each other).
- *Type cross-reference* - a method's signature (parameter or return type) names another class defined in the file, as with a token/token-source pair where one constructs or returns the other.
- *Body reference* - one class's body names the other: constructing it, raising or catching it, calling its static members, or declaring it inside itself. Matching is by token text, so a same-named local also links.

If the resulting graph still splits into more than one family, a naming-affix fallback (shared prefix or suffix across class names, e.g. `FooError`/`BarError`) gets one last chance to treat the whole file as one family before it's flagged. Unlike the function-count check's type-diversity signal, an unconnected class graph is only an absence of positive evidence, not a positive measurement of diversity - so it isn't treated as authoritative over naming.

The single-class-responsibility angle — a "god class" carrying too much by itself — is now covered by the [god class](god-class.md) sub-check, which flags one type whose methods span too many unrelated domains. It explicitly does *not* flag a stateless value type with a rich but cohesive combinator API (like an `Option` of combinators), since that is cohesion rather than sprawl.

## Example

```python
# utils.py, 9 unrelated helper functions, well past the util-file threshold of 8
def parse_date(s): ...
def format_currency(v): ...
def slugify(s): ...
def retry(fn): ...
def hash_password(p): ...
def send_email(to, body): ...
def resize_image(img): ...
def validate_email(s): ...
def flatten(lst): ...
```

## Configuration

- `energyStateAnalyzer.coherence.largeFunctionLines` (default `20`), count of code lines (blank, comment, and documentation lines excluded) above which a function counts as "large."
- `energyStateAnalyzer.coherence.maxLargeFunctions` (default `5`), number of large functions a file can contain before it's flagged.
- `energyStateAnalyzer.coherence.singleDomainNameShare` (default `0.7`), share of a file's functions that must share a leading name word, or belong to one group of functions that reference one another, to be treated as one coherent domain.
- `energyStateAnalyzer.coherence.maxTypeDiversityRatio` (default `0.4`), maximum ratio of distinct parameter/return base types to typed functions for a file to be treated as one type-cohesive module.
- `energyStateAnalyzer.coherence.minTypedCoverage` (default `0.5`), minimum share of a file's functions that must carry an explicit type annotation before `maxTypeDiversityRatio` is trusted; below this the detector falls back to `singleDomainNameShare`.
- `energyStateAnalyzer.coherence.siblingOpenThreshold` (default `7`), minimum number of opened modules sharing a parent namespace before F# import scope sprawl is flagged. Raising it relaxes the sibling-open check; lowering it tightens it.
- `energyStateAnalyzer.coherence.importBreadthThreshold` (default `10`), minimum number of distinct modules outside the standard library a file draws from before "import sprawl" is flagged. Raising it relaxes the breadth check; lowering it tightens it.
- `energyStateAnalyzer.coherence.highImportBreadthThreshold` (default `15`), distinct-module count above which import sprawl is reported at high severity.
- `energyStateAnalyzer.coherence.countTypeOnlyImports` (default `true`), whether TypeScript `import type { … }` statements count toward import breadth and member fan-out. Set it to `false` when the project's own lint already caps runtime imports; imports with inline `type` specifiers always count.
- `energyStateAnalyzer.coherence.memberImportFanOutThreshold` (default `10`), minimum number of declarations imported from a single source before "import member fan-out" is flagged. Raising it relaxes the fan-out check; lowering it tightens it.
- `energyStateAnalyzer.coherence.utilsFileFunctionCount` (default `8`), function count above which a file whose name contains `util`, `helper`, or `common` is flagged for function-count sprawl. Raising it relaxes the utils-file check; lowering it tightens it.
- `energyStateAnalyzer.coherence.genericFunctionCount` (default `12`), function count above which any file is flagged for function-count sprawl. Raising it relaxes the check; lowering it tightens it.
- `energyStateAnalyzer.coherence.highFunctionCount` (default `15`), function count above which function-count sprawl is reported at high severity instead of medium.
- `energyStateAnalyzer.coherence.largeFunctionSeverityMultiplier` (default `1.5`), multiplier applied to `maxLargeFunctions`; a file with more large functions than this times the bar is flagged at high severity instead of medium (e.g. 5 × 1.5 = 7.5).

The function-count sprawl thresholds are configurable: `utilsFileFunctionCount` (8 for utils/helper/common-named files), `genericFunctionCount` (12 generic), and `highFunctionCount` (15, the high-severity cutoff); plus `largeFunctionSeverityMultiplier` (1.5) on the large-function severity bar. The import signals are configurable via `siblingOpenThreshold`, `importBreadthThreshold`/`highImportBreadthThreshold` (distinct-module breadth and its high-severity cutoff), and `memberImportFanOutThreshold` for non-Kotlin languages; Kotlin uses its fixed 30-declaration bar. Wildcard imports are structural findings and need no count threshold.

### Known limitations of the type-cohesion signal

- Wrapper generics (`Optional[str]`, `Dict[str, int]`) normalize to their wrapper base (`Optional`, `Dict`), not the wrapped domain type — same for F#'s postfix `int option` syntax, which has no bracket at all and produces no signal. Unwrapping common wrappers per language would reopen the per-language special-casing the shared, text-based normalizer is designed to avoid.
- Function-shaped parameter types (callbacks) and TypeScript's array shorthand (`number[]`, as opposed to `Array<number>`) don't contribute a signal either — the former because a callback parameter's type says nothing about a function's own domain, the latter because it isn't the bracket syntax the normalizer looks for.
- C++ qualified names such as `std::string` and generic heads such as `std::vector<T>` are recognized,
  but aliases, concepts, deduced `auto`, and types created through macros are not resolved semantically.
