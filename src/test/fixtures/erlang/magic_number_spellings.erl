-module(magic_number_spellings).
-export([f/1]).
f(X) -> X + 16#FF + 2#101 + 1_000 + 16#01.
