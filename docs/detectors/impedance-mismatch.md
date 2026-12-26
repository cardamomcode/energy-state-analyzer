# Impedance Mismatch (ESA020)

Flags a function whose callers in one file agree on how they adapt to it: most of them convert the same argument in the same way, or pass the same constant. One call that adapts is ordinary code. Agreement among the calls is evidence that the function's shape does not fit its callers.

## What it flags

Checked per file and per callee, with at most one finding for each callee. A callee is reported when the file calls it at least three times and at least three quarters of those calls make the same adaptation to the same argument:

1. **The same conversion.** The argument is the result of calling a named function on one value, `load(wheel, canonicalize(name))` or `save(store, json.dumps(record))`, or of calling a method without arguments on a value, `show(out, title.strip())`.
2. **The same constant.** The argument is the same number, string, boolean, or null at every call: `pad(day, 2)`, `run(command, show_stdout=False)`.

An argument passed by name is compared by its name, and any other argument by its position.

A callee is known by the name it is called by: `load`, `json.dumps`, `fs::read_to_string`, `self.store`. Calls on a receiver are one callee only when the receiver is written in the same way, so `item.invoke()` and `job.invoke()` are two callees. A callee that is not a name or a path of names, such as the result of another call, is not considered.

The finding is reported at the function's definition when the file defines exactly one function of that name, and otherwise at the first agreeing call. A method called on its own object, `self.record(…)` or `this.record(…)`, is looked up by its plain name among the functions of the class the call is written in, so it is never matched to a function outside that class, and the same method name in two classes is two callees. In Erlang the number of arguments is part of a function's name, so `label/1` and `label/2` are two callees. Its message states how many calls agree and names the lines of the first three. When the calls of one callee agree on several arguments, the message names each of them.

All findings have low severity. The finding does not prove that the function is wrong, and it suggests no rewrite. It asks for a review of the function's shape.

## What it does not flag

- **The only argument of a function the file does not define.** `Some(count.into())` and `list(found.values())` compose two functions. Syntax cannot tell a general container, which has no other shape to take, from a function of your project, and a definition in the same file is the evidence there is. A function the file defines is reported for its only argument too.
- **Conversions the language dictates.** In Rust, the methods `clone`, `to_owned`, `as_ref`, `as_mut`, `borrow`, `borrow_mut`, `as_str`, `as_deref`, and `as_deref_mut`, and the functions `Arc::clone` and `Rc::clone`, follow from ownership, not from the shape of the function. A borrow written as `&value` is no call and is never a conversion. In C++, `std::move` and `std::forward` are left out for the same reason, by those names only: a function of your own called `move` is a conversion like any other.
- **Constructors that give a value its type.** A typed function asks its callers for a typed value, so `join(root, Path("settings.json"))` is how the function is meant to be called, and it is what [primitive obsession](primitive-obsession.md) advises. This covers an F# union case written without a path, and in Rust and Kotlin any function whose last name starts with an uppercase letter: an enum variant, a tuple struct, or a class. The other languages construct with a keyword or spell conversions the same way (`Number(text)`, `Decimal(text)`), so there a capitalized function counts as a conversion.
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

## Relation to other rules

- [Duplicates](../cli.md#code-written-more-than-once---duplicates) finds copies of at least 30 tokens and says they should be one piece. An adaptation is a few tokens, and this rule says something else: the function that is called has the wrong shape.
- [Opaque boolean literal](opaque-boolean-literal.md) reports each unlabeled `true` or `false` among other arguments. When most calls pass the same one, this rule reports the function as well.
- [Primitive obsession](primitive-obsession.md) and [parse, don't validate](parse-dont-validate.md) judge a function by its declaration. This rule judges it by its calls.

## Known limitations

Runs for Python, F#, TypeScript, Kotlin, C++, C#, Erlang, and Rust.

The rule reads one file at a time. It does not see the calls of a function in other files, so a function whose callers are spread thinly over many files is not reported, and callers that agree only within one file are.

Two functions of the same name on different types count as one callee when they are called by the same written name. In Rust, a method called on `self` is matched only to a definition in the same `impl` block. F# has no class node to match by, so `this.Record(…)` is matched to any function of that name outside a type. A name that is bound to different values in different functions of one file, such as a local `row` in each, is one callee too.

Only the argument side is read. What every caller does with the result (`.unwrap()`, `[0]`, a conversion of the error) and what every caller wraps the call in (the same guard, the same `try`) are not reported yet.

In F#, a value piped into a function is its last argument, so `name |> canonicalize |> load wheel` and `load wheel (canonicalize name)` are the same call. Other operators that pass a value, such as `<|` and `>>`, are not read. A sole tuple is read as the arguments of the call. A named argument inside a tuple is compared by its position.

In Rust and C++, a call that states type arguments, `parse::<u8>(text)`, is not considered, and macro invocations are not parsed. In Kotlin, a trailing lambda is not among the arguments.

## Configuration

The rule has no thresholds. Switch it off with `--disable impedance-mismatch`, or with `energyStateAnalyzer.impedanceMismatch.enabled` in VS Code. Suppress one finding with `esa-ignore: impedance-mismatch` on its line.
