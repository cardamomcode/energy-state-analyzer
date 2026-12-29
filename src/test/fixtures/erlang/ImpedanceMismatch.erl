-module(impedance_mismatch).
-export([flagged_wheel_lookup/2, flagged_lazy_lookup/2, flagged_cached_lookup/2]).

%% flagged — every caller converts the name in the same way before the lookup
flagged_wheel_lookup(Wheel, Name) ->
    load_distribution(Wheel, canonicalize(Name)).

flagged_lazy_lookup(Wheel, Request) ->
    load_distribution(Wheel, canonicalize(request_name(Request))).

flagged_cached_lookup(Cache, Name) ->
    Wheel = cache:find(Cache, Name),
    load_distribution(Wheel, canonicalize(Name)).

%% flagged — every caller passes the same constant
flagged_read_settings(Path) ->
    open_store(Path, "readonly").

flagged_read_history(Path) ->
    open_store(Path, "readonly").

flagged_read_index(Root) ->
    open_store(index_of(Root), "readonly").

clean_write_journal(Path) ->
    open_store(Path, "append").

%% flagged — the only argument of a function counts too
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

%% clean — a function this file does not define: the file cannot say whose it is
clean_composed(First, Second, Third) ->
    [wrap:one(encode(First)), wrap:one(encode(Second)), wrap:one(encode(Third))].

%% clean — a function of another module is not defined in this file
clean_remote(Store, First, Second, Third) ->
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

%% clean — a built-in: this file does not define it
clean_builtin(First, Second, Third) ->
    [element(1, First), element(1, Second), element(1, Third)].

%% the functions the cases above call: a finding is reported at the definition
load_distribution(Wheel, Name) ->
    maps:get(Name, Wheel).

open_store(Path, Mode) ->
    {store, Path, Mode}.

save_record(Store, Record) ->
    [Record | Store].

enqueue(Queue, Job) ->
    queue:in(Job, Queue).
