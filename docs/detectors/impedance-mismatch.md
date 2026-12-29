# Impedance Mismatch (ESA020)

> **Opt-in.** The rule is new and is off by default. Switch it on with `--enable impedance-mismatch` on the command line, or with `energyStateAnalyzer.impedanceMismatch.enabled` in VS Code.

Flags a function that a file defines and whose callers in that file agree on how they adapt to it: most of them convert the same argument in the same way, pass the same constant, or handle the result in the same way. One call that adapts is ordinary code. Agreement among the calls is evidence that the function's shape does not fit its callers.

The function is in the file, so it is yours to change, and the finding is reported at its definition.

## What it flags

Checked per file, with at most one finding for each function. A function is reported when at least three of its calls in the file, and at least three quarters of them, make the same adaptation (both numbers can be [configured](#configuration)):

1. **The same conversion.** The argument is the result of calling a named function on one value, `load(wheel, canonicalize(name))` or `save(store, json.dumps(record))`, or of calling a method without arguments on a value, `show(out, title.strip())`.
2. **The same constant.** The argument is the same number, string, boolean, or null at every call: `pad(day, 2)`, `run(command, show_stdout=False)`.
3. **The same handling of the result.** Right at the call, the callers invoke the same method on the result with the same arguments, `narrow(count).unwrap()` or `parse(text).map_err(Failure::Parse)`, take the same part of it by a constant index, `guess_type(path)[0]`, or in F# pipe it into the same function of a module with the same arguments, `tryLimit key |> Option.defaultValue 0`.

An argument passed by name is compared by its name, and any other argument by its position.

A handling is compared as it is written, arguments included, apart from line breaks and runs of spaces. Callers that each pass `.map(…)` a closure of their own do their own work on the result and do not agree. Parentheses, an `await`, and a Rust `?` between the call and the handling are looked through, so `parse(text)?.len()` handles the result with `.len()`.

The message states how many calls agree and names the lines of the first three. When the calls of one function agree on several adaptations, the message names each of them.

All findings have low severity. The finding does not prove that the function is wrong, and it suggests no rewrite. It asks for a review of the function's shape.

## Which calls are counted

A call is counted for a function when the file proves that it calls that function: exactly one of the functions the call can see has its name and takes the number of arguments it passes.

- A plain call, `load(…)`, sees the functions of its own named module (Rust and F#), and in C#, Kotlin, and C++ also the methods of the class it is written in.
- A method called on its own object, `self.record(…)` or `this.record(…)`, sees the methods of the class the call is written in. The same method name in two classes is two functions. A C++ method written outside its class, `void Store::put(…) {}`, belongs to the class it names.
- A function nested in another is seen only by the calls inside that one.
- In Erlang the number of arguments is part of a function's name, so `label/1` and `label/2` are two functions.

So overloads with different numbers of parameters are counted apart, and so are functions of the same name in two modules.

When one call of a name is not proven, no call of that name is counted, and nothing is reported for it. The share in a finding would otherwise leave some of the function's calls out. A call is not proven when:

- two functions of the name could take it, or one of them has a default value or a variable number of parameters;
- the call spreads its arguments;
- the file also imports the name, or an import of every name (`from lib import *`, an F# `open`) follows the definition and may replace it. In Rust a definition always wins over `use other::*`.

## What it does not flag

- **Functions the file does not define.** A function from a library, from another file of your project, or of the language itself is not reported, whatever its callers agree on: `warnings.warn(text, stacklevel=2)`, `getattr(item, name, None)`, `Some(count.into())`. One file cannot say whose function it is, and a library's own conventions look the same as a mismatch.
- **Methods called on a value.** `metadata.get(key, "")` and `counts.entry(key).or_default()` are not matched to a definition, also when the file defines a method of that name. Syntax does not say what type the value has.
- **Conversions the language dictates.** In Rust, the methods `clone`, `to_owned`, `as_ref`, `as_mut`, `borrow`, `borrow_mut`, `as_str`, `as_deref`, and `as_deref_mut`, and the functions `Arc::clone` and `Rc::clone`, follow from ownership, not from the shape of the function. A borrow written as `&value` is no call and is never a conversion. In C++, `std::move` and `std::forward` are left out for the same reason, by those names only: a function of your own called `move` is a conversion like any other.
- **Constructors that give a value its type.** A typed function asks its callers for a typed value, so `join(root, Path("settings.json"))` is how the function is meant to be called, and it is what [primitive obsession](primitive-obsession.md) advises. This covers an F# union case written without a path, and in Rust and Kotlin any function whose last name starts with an uppercase letter: an enum variant, a tuple struct, or a class. The other languages construct with a keyword or spell conversions the same way (`Number(text)`, `Decimal(text)`), so there a capitalized function counts as a conversion.
- **The result of a constructor.** An object is made to be used, so `Self::new(…).configure(…)` at every call says nothing about `new`. This covers a function whose last name starts with an uppercase letter in Python, TypeScript, Kotlin, Rust, and F# (without a path), and the Rust functions named `new`, `default`, and `builder`.
- **Negating the result or wrapping it.** `!is_comment(node)`, `Some(find(key))`, and an F# `find key |> Some` are not read. Callers agree on these without the function having the wrong shape.
- **Test code.** A test file calls its helpers with the same literals on purpose. Recognition follows the same test-directory and file-name rules as [magic numbers](magic-numbers.md), and covers test scopes inside a production file. `--include-test-files` does not change this.

## Example

```python
def load_distribution(wheel, name):
    ...

def from_wheel(wheel, name):
    return load_distribution(wheel, canonicalize(name))

def from_request(wheel, request):
    return load_distribution(wheel, canonicalize(request.name))

def from_cache(cache, name):
    return load_distribution(cache.find(name), canonicalize(name))
```

This produces one finding at `load_distribution`: 3 of 3 calls pass argument 2 as `canonicalize(…)`. Every caller must remember the conversion, and one that forgets it still runs. The function can take the name as its callers have it:

```python
def load_distribution(wheel, name):
    name = canonicalize(name)
    ...
```

A constant that most callers pass is a candidate for a default value, or for a second function named after what the constant selects.

The result side reads the same way:

```rust
fn narrow(value: usize) -> Option<u32> {
    u32::try_from(value).ok()
}

let first = narrow(first).unwrap();
let second = narrow(second).unwrap();
let third = narrow(third).unwrap();
```

This produces one finding at `narrow`: 3 of 3 calls handle the result with `.unwrap()`. The callers want a number and none of them handles the failure, so the function can return the number and state once why the conversion cannot fail. When every caller converts the error in the same way, `.map_err(Failure::Parse)`, a `From` conversion between the two error types leaves a plain `?`.

## Relation to other rules

- [Duplicates](../cli.md#code-written-more-than-once---duplicates) finds copies of at least 30 tokens and says they should be one piece. An adaptation is a few tokens, and this rule says something else: the function that is called has the wrong shape.
- [Opaque boolean literal](opaque-boolean-literal.md) reports each unlabeled `true` or `false` among other arguments. When most calls of a function in its own file pass the same one, this rule reports the function as well.
- [Primitive obsession](primitive-obsession.md) and [parse, don't validate](parse-dont-validate.md) judge a function by its declaration. This rule judges it by its calls.

## Known limitations

Runs for Python, F#, TypeScript, Kotlin, C++, C#, Erlang, and Rust.

The rule reads one file at a time, and reports only what one file can show. A function whose callers are in other files is not reported, and neither is a function your project defines in another file.

Typing stubs count as definitions. A Python function with `@overload` declarations has several functions of its name that can take a call, so it is not reported.

An import is not followed to what it names. A Rust function that a child module imports by name, `use super::parse`, is not reported.

A call sees only the functions of its own named module, not those of the modules around it. A Rust call from a child module that reaches a function through `use super::*`, and an F# call from a nested module, is therefore not proven. One such call is enough for the function not to be reported at all, however many calls in its own module agree.

In C++, default values are read from the definition only. A function that states them in a prototype or in its class, and is defined apart from it, is not reported when a call leaves one out.

Overloads that differ only in the types of their parameters are not told apart, so their calls are not counted. A method called on its own object is matched only to a definition in the same block of code for its type: the same `impl` block in Rust, the same part of a `partial class` in C#, where this holds for a plain call too, and in F# the type itself or the same `type … with` extension. When a call reaches a method in another part, the method is not reported.

What every caller wraps the call in (the same guard, the same `try`) is not reported. On the result side, a field read from the result, `find(key).name`, and an index that is not a constant are not read. Erlang has no method, index, or pipe to handle a result with, so only its arguments are read.

In F#, a value piped into a function called by a plain name is its last argument, so `name |> canonicalize |> load wheel` and `load wheel (canonicalize name)` are the same call. Other operators that pass a value, such as `<|` and `>>`, are not read. A sole tuple is read as the arguments of the call. A named argument inside a tuple is compared by its position.

In Rust and C++, a call that states type arguments, `parse::<u8>(text)`, is not considered, and macro invocations are not parsed. In Kotlin, a trailing lambda is not among the arguments.

## Configuration

The rule is off by default. Switch it on with `--enable impedance-mismatch` (or run it alone with `--only impedance-mismatch`), or with `energyStateAnalyzer.impedanceMismatch.enabled` in VS Code. The language server (`--lsp`) takes no flags and does not run it.

Two thresholds are set in `.esaconfig.json`:

```json
{ "impedanceMismatch": { "minCalls": 3, "minShare": 0.75 } }
```

- `minCalls` (default `3`) is the fewest calls that must make the same adaptation. It is never read as fewer than two.
- `minShare` (default `0.75`) is the least share of the function's calls in the file that must make it, from 0 to 1.

Raise `minCalls` for fewer and stronger findings. Suppress one finding with `esa-ignore: impedance-mismatch` on its line.
