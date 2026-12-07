-module(control_flow).

clean_branching(X) ->
    case X of
        ready -> ok;
        _ -> error
    end.

incomplete_branching(X) ->
    case X of
        ready -> ok
    end.

flagged_branching(X) ->
    case X of
        a -> seen(a), a;
        b -> seen(b), b;
        c -> seen(c), c;
        d -> seen(d), d;
        e -> seen(e), e;
        f -> seen(f), f;
        g -> seen(g), g;
        h -> seen(h), h;
        i -> seen(i), i;
        j -> seen(j), j;
        k -> seen(k), k;
        _ -> seen(X), unknown
    end.

deep_nesting(X) ->
    case X of
        a -> case X of
            b -> case X of
                c -> case X of
                    d -> case X of
                        e -> case X of
                            f -> ok;
                            _ -> error
                        end;
                        _ -> error
                    end;
                    _ -> error
                end;
                _ -> error
            end;
            _ -> error
        end;
        _ -> error
    end.

clean_strings(X) -> X =:= "idle".

flagged_strings(X) ->
    X =:= "ready" orelse X =:= "ready".
