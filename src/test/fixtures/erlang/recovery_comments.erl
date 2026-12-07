%% A comment is not an expression: commenting a `try` body does not make it a broad protected
%% scope.
-module(recovery_comments).
-export([commented_boundary/0, broad_boundary/0]).

%% Negative: two protected expressions of nine; the twelve comment lines are not counted.
commented_boundary() ->
    load(), parse(), check(), plan(), apply(), report(),
    try
        %% step 1: why this call is protected
        %% step 2: why this call is protected
        %% step 3: why this call is protected
        %% step 4: why this call is protected
        %% step 5: why this call is protected
        %% step 6: why this call is protected
        %% step 7: why this call is protected
        %% step 8: why this call is protected
        %% step 9: why this call is protected
        %% step 10: why this call is protected
        %% step 11: why this call is protected
        %% step 12: why this call is protected
        send(),
        confirm()
    catch
        _:_ -> recover()
    end.

%% Positive: eight protected expressions of ten, counted without the comments.
broad_boundary() ->
    load(),
    try
        %% The whole pipeline sits inside the boundary.
        parse(), check(), plan(), apply(),
        %% Still one boundary.
        report(), send(), confirm(), archive()
    catch
        _:_ -> recover()
    end.
