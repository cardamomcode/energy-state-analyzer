# Impedance Mismatch (ESA020)

> **Opt-in.** The rule is new and is off by default. Switch it on with `--enable impedance-mismatch` on the command line, or with `energyStateAnalyzer.impedanceMismatch.enabled` in VS Code.

Flags a function whose callers in one file agree on how they adapt to it: most of them convert the same argument in the same way, pass the same constant, or handle the result in the same way. One call that adapts is ordinary code. Agreement among the calls is evidence that the function's shape does not fit its callers.

## What it flags

Checked per file and per callee, with at most one finding for each callee. A callee is reported when at least three calls in the file, and at least three quarters of its calls there, make the same adaptation (both numbers can be [configured](#configuration)):

1. **The same conversion.** The argument is the result of calling a named function on one value, `load(wheel, canonicalize(name))` or `save(store, json.dumps(record))`, or of calling a method without arguments on a value, `show(out, title.strip())`.
2. **The same constant.** The argument is the same number, string, boolean, or null at every call: `pad(day, 2)`, `run(command, show_stdout=False)`.

3. **The same handling of the result.** Right at the call, the callers invoke the same method on the result with the same arguments, `narrow(count).unwrap()` or `parse(text).map_err(Failure::Parse)`, take the same part of it by a constant index, `guess_type(path)[0]`, or in F# pipe it into the same function of a module with the same arguments, `tryLimit key |> Option.defaultValue 0`.

An argument passed by name is compared by its name, and any other argument by its position.

A handling is compared as it is written, arguments included, apart from line breaks and runs of spaces. Callers that each pass `.map(…)` a closure of their own do their own work on the result and do not agree. Parentheses, an `await`, and a Rust `?` between the call and the handling are looked through, so `parse(text)?.len()` handles the result with `.len()`.

A callee is known by the name it is called by: `load`, `json.dumps`, `fs::read_to_string`, `self.store`. Calls on a receiver are one callee only when the receiver is written in the same way, so `item.invoke()` and `job.invoke()` are two callees. A callee that is not a name or a path of names, such as the result of another call, is not considered.

When the file defines several functions of one name, the calls are counted apart by the function they call, but only when the file proves that function for every one of them. A call is proven when exactly one of the functions it can see takes the number of arguments it passes. A plain call sees the functions of its own named module (Rust and F#), and in C#, Kotlin, and C++ also the methods of the class it is written in; a method called on its own object sees the methods of its class. A function nested in another is seen only by the calls inside that one. So overloads with different numbers of parameters are counted apart, and so are functions of the same name in two modules. All calls of the name stay one callee when one of them is not proven: two overloads could take it, one of them has a default value or a variable number of parameters, the call spreads its arguments, the name is imported, or an import of every name (`from lib import *`, an F# `open`) follows the definition and may replace it. Calls written differently are never counted together.

The finding is reported at the function's definition when the calls are proven to call it or the file defines exactly one function of that name, and otherwise at the first agreeing call. A method called on its own object, `self.record(…)` or `this.record(…)`, is looked up by its plain name among the functions of the class the call is written in, so it is never matched to a function outside that class, and the same method name in two classes is two callees. In Erlang the number of arguments is part of a function's name, so `label/1` and `label/2` are two callees. Its message states how many calls agree and names the lines of the first three. When the calls of one callee agree on several adaptations, the message names each of them.

All findings have low severity. The finding does not prove that the function is wrong, and it suggests no rewrite. It asks for a review of the function's shape.

## What it does not flag

- **The only argument of a function the file does not define.** `Some(count.into())` and `list(found.values())` compose two functions. Syntax cannot tell a general container, which has no other shape to take, from a function of your project, and a definition in the same file is the evidence there is. A function the file defines is reported for its only argument too.
- **Conversions the language dictates.** In Rust, the methods `clone`, `to_owned`, `as_ref`, `as_mut`, `borrow`, `borrow_mut`, `as_str`, `as_deref`, and `as_deref_mut`, and the functions `Arc::clone` and `Rc::clone`, follow from ownership, not from the shape of the function. A borrow written as `&value` is no call and is never a conversion. In C++, `std::move` and `std::forward` are left out for the same reason, by those names only: a function of your own called `move` is a conversion like any other.
- **Constructors that give a value its type.** A typed function asks its callers for a typed value, so `join(root, Path("settings.json"))` is how the function is meant to be called, and it is what [primitive obsession](primitive-obsession.md) advises. This covers an F# union case written without a path, and in Rust and Kotlin any function whose last name starts with an uppercase letter: an enum variant, a tuple struct, or a class. The other languages construct with a keyword or spell conversions the same way (`Number(text)`, `Decimal(text)`), so there a capitalized function counts as a conversion.
- **A constant passed to a method on a value, and the result of one.** `metadata.get(key, "")`, `counts.entry(key).or_default()`, and `text.rsplit(',').next()` are how a library is meant to be used, and the file cannot say whose method it is. A conversion of an argument is still read: `pre.find(input.haystack(), span)`. Constants and results are read for a function called by a plain name, for a method called on its own object, and for a member of a type or a module: a path that starts with an uppercase letter, a Rust or C++ path written with `::`, and, in a language where a member access can reach into a module, a path whose first name the file imports.
- **Built-in functions.** The constants passed to a function of the language or its standard library, and what callers do with its result, say nothing about a shape you can change: `getattr(item, name, None)`, `open(path, "wb")`, `defaultArg flag false`. A conversion of an argument is still read. The functions are [listed below](#built-in-functions), and one of that name which the file defines is read as your own.
- **The result of a constructor.** An object is made to be used, so `Builder::new(…).configure(…)` at every call says nothing about `new`. This covers a function whose last name starts with an uppercase letter in Python, TypeScript, Kotlin, Rust, and F# (without a path), the Rust functions named `new`, `default`, and `builder`, and Python's `super()`.
- **The result of a chained collection function.** In F#, the functions of `Option`, `ValueOption`, `Result`, `List`, `Seq`, `Array`, `Map`, `Set`, `String`, `Async`, `Task`, and `Observable` are made to take what another returns. In Rust, `iter`, `iter_mut`, and `into_iter` on the result are left out with the other dictated methods.
- **Negating the result or wrapping it.** `!is_comment(node)`, `Some(find(key))`, and an F# `find key |> Some` are not read. Callers agree on these without the function having the wrong shape.
- **Test code.** A test file calls its helpers with the same literals on purpose. Recognition follows the same test-directory and file-name rules as [magic numbers](magic-numbers.md), and covers test scopes inside a production file. `--include-test-files` does not change this.

## Example

```python
def from_wheel(wheel, name):
    return load_distribution(wheel, canonicalize(name))

def from_request(wheel, request):
    return load_distribution(wheel, canonicalize(request.name))

def from_cache(cache, name):
    return load_distribution(cache.find(name), canonicalize(name))
```

This produces one finding: 3 of 3 calls to `load_distribution` pass argument 2 as `canonicalize(…)`. Every caller must remember the conversion, and one that forgets it still runs. The function can take the name as its callers have it:

```python
def load_distribution(wheel, name):
    name = canonicalize(name)
    ...
```

When the function is not yours to change, write the adaptation once:

```python
def load_named(wheel, name):
    return load_distribution(wheel, canonicalize(name))
```

A constant that most callers pass is a candidate for a default value, or for a second function named after what the constant selects.

The result side reads the same way:

```rust
let first = u32::try_from(first).unwrap();
let second = u32::try_from(second).unwrap();
let third = u32::try_from(third).unwrap();
```

This produces one finding: 3 of 3 calls to `u32::try_from` handle the result with `.unwrap()`. The callers want a number and none of them handles the failure, so one function that returns the number, and states why the conversion cannot fail, says it once. When every caller converts the error in the same way, `.map_err(Failure::Parse)`, a `From` conversion between the two error types leaves a plain `?`.

## Relation to other rules

- [Duplicates](../cli.md#code-written-more-than-once---duplicates) finds copies of at least 30 tokens and says they should be one piece. An adaptation is a few tokens, and this rule says something else: the function that is called has the wrong shape.
- [Opaque boolean literal](opaque-boolean-literal.md) reports each unlabeled `true` or `false` among other arguments. When most calls pass the same one, this rule reports the function as well.
- [Primitive obsession](primitive-obsession.md) and [parse, don't validate](parse-dont-validate.md) judge a function by its declaration. This rule judges it by its calls.

## Known limitations

Runs for Python, F#, TypeScript, Kotlin, C++, C#, Erlang, and Rust.

The rule reads one file at a time. It does not see the calls of a function in other files, so a function whose callers are spread thinly over many files is not reported, and callers that agree only within one file are.

A method of your own type called on a value, `dfa.match_pattern(id, 0)`, cannot be told from a library's, so its constants and its result are not read. Two functions of the same name on different types count as one callee when they are called by the same written name on a value. Overloads that differ only in the types of their parameters are one callee. In Rust, a method called on `self` is matched only to a definition in the same `impl` block. F# has no class node to match by, so `this.Record(…)` is matched to any function of that name outside a type. A name that is bound to different values in different functions of one file, such as a local `row` in each, is one callee too.

What every caller wraps the call in (the same guard, the same `try`) is not reported yet. On the result side, a field read from the result, `find(key).name`, and an index that is not a constant are not read. Erlang has no method, index, or pipe to handle a result with, so only its arguments are read. In TypeScript, a module imported whole, `import * as path from "path"`, is not known by its local name, so the results of its functions are not read.

In F#, a value piped into a function called by a plain name is its last argument, so `name |> canonicalize |> load wheel` and `load wheel (canonicalize name)` are the same call. A value piped into a function of a module, `find key |> Option.defaultValue 0`, is read from the other side only, as a handling of the result of `find`, so that one pipe is one finding. Other operators that pass a value, such as `<|` and `>>`, are not read. A sole tuple is read as the arguments of the call. A named argument inside a tuple is compared by its position.

In Rust and C++, a call that states type arguments, `parse::<u8>(text)`, is not considered, and macro invocations are not parsed. In Kotlin, a trailing lambda is not among the arguments.

## Built-in functions

These are known by the name they are called by. Rust has none, since its macros are not parsed and `Some`, `Ok`, and `Err` are constructors.

| Language | Functions |
| --- | --- |
| Python | `getattr`, `setattr`, `hasattr`, `isinstance`, `issubclass`, `open`, `print`, `range`, `round`, `int`, `float`, `str`, `bytes`, `len`, `sorted`, `enumerate`, `zip`, `min`, `max`, `sum`, `divmod`, `pow`, `iter`, `next`, `map`, `filter`, `any`, `all`, `format`, `repr`, `type`, `vars`, `input` |
| F# | `defaultArg`, `failwith`, `failwithf`, `invalidArg`, `invalidOp`, `nullArg`, `raise`, `sprintf`, `printf`, `printfn`, `eprintf`, `eprintfn`, `string`, `int`, `float`, `box`, `unbox`, `ignore`, `fst`, `snd`, `not`, `max`, `min`, `abs`, `round`, `id` |
| TypeScript | `parseInt`, `parseFloat`, `Number`, `String`, `Boolean`, `BigInt`, `isNaN`, `setTimeout`, `setInterval`, `require`, `JSON.stringify`, `JSON.parse`, `Math.max`, `Math.min`, `Math.round`, `Math.pow`, `Object.assign`, `Object.keys`, `Array.from`, `Number.parseInt`, `Number.parseFloat`, `console.log`, `console.error`, `console.warn` |
| Kotlin | `listOf`, `mutableListOf`, `setOf`, `mutableSetOf`, `mapOf`, `mutableMapOf`, `arrayOf`, `println`, `print`, `require`, `check`, `error`, `repeat`, `maxOf`, `minOf` |
| C# | `string.Format`, `String.Format`, `string.Join`, `String.Join`, `Console.WriteLine`, `Console.Write`, `Math.Max`, `Math.Min`, `Math.Round`, `Math.Pow`, `Convert.ToInt32`, `int.Parse` |
| C++ | `std::max`, `std::min`, `std::get`, `std::to_string`, `printf`, `fprintf`, `snprintf`, `memcpy`, `memset`, `strcmp`, `strlen` |
| Erlang | `element`, `setelement`, `hd`, `tl`, `length`, `error`, `throw`, `exit`, `erlang:element`, `erlang:setelement`, `erlang:error`, `io:format`, `io_lib:format`, `lists:keyfind`, `proplists:get_value`, `maps:get`, with any number of arguments |

## Configuration

The rule is off by default. Switch it on with `--enable impedance-mismatch` (or run it alone with `--only impedance-mismatch`), or with `energyStateAnalyzer.impedanceMismatch.enabled` in VS Code. The language server (`--lsp`) takes no flags and does not run it.

Two thresholds are set in `.esaconfig.json`:

```json
{ "impedanceMismatch": { "minCalls": 3, "minShare": 0.75 } }
```

- `minCalls` (default `3`) is the fewest calls that must make the same adaptation. It is never read as fewer than two.
- `minShare` (default `0.75`) is the least share of the function's calls in the file that must make it, from 0 to 1.

Raise `minCalls` for fewer and stronger findings. Suppress one finding with `esa-ignore: impedance-mismatch` on its line.
