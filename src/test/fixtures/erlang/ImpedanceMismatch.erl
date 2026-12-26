-module(impedance_mismatch).
-export([flagged_wheel_lookup/2, flagged_lazy_lookup/2, flagged_cached_lookup/2]).

%% flagged — every caller converts the name in the same way before the lookup
flagged_wheel_lookup(Wheel, Name) ->
    distributions:load(Wheel, canonicalize(Name)).

flagged_lazy_lookup(Wheel, Request) ->
    distributions:load(Wheel, canonicalize(request_name(Request))).

flagged_cached_lookup(Cache, Name) ->
    Wheel = cache:find(Cache, Name),
    distributions:load(Wheel, canonicalize(Name)).

%% flagged — every caller passes the same constant
flagged_read_settings(Path) ->
    open_store(Path, "readonly").

flagged_read_history(Path) ->
    open_store(Path, "readonly").

flagged_read_index(Root) ->
    open_store(index_of(Root), "readonly").

clean_write_journal(Path) ->
    open_store(Path, "append").

%% flagged at the definition — the file defines the function, so its only argument counts
describe(Label) ->
    "[" ++ Label ++ "]".

flagged_heading(Title) ->
    describe(trim(Title)).

flagged_footer(Note) ->
    describe(trim(Note)).

flagged_caption(Figure) ->
    describe(trim(Figure)).

%% clean — the callers convert in different ways
clean_encoded(Store, Record) ->
    save_record(Store, encode(Record)).

clean_compressed(Store, Record) ->
    save_record(Store, compress(Record)).

clean_plain(Store, Record) ->
    save_record(Store, Record).

%% clean — two calls are too few to agree
clean_first_of_two(Queue, Job) ->
    enqueue(Queue, serialize(Job)).

clean_second_of_two(Queue, Job) ->
    enqueue(Queue, serialize(Job)).

%% clean — the only argument of a function defined elsewhere: composing, not adapting
clean_composed(First, Second, Third) ->
    [wrap:one(encode(First)), wrap:one(encode(Second)), wrap:one(encode(Third))].

%% flagged — a conversion by a function of another module, before a call of arity 2
flagged_remote(Store, First, Second, Third) ->
    [records:put(Store, string:trim(First)),
     records:put(Store, string:trim(Second)),
     records:put(Store, string:trim(Third))].

%% clean — label/1 and label/2 are two functions, so their calls are counted apart
label(Text) ->
    label(Text, plain).

label(Text, Style) ->
    {Text, Style}.

clean_arity(First, Second) ->
    [label(trim(First)), label(trim(Second)), label(First, bold), label(Second, bold)].

%% clean — a constant passed to a built-in: how it is meant to be called
clean_builtin(First, Second, Third) ->
    [element(1, First), element(1, Second), element(1, Third)].
