-module(anonymous).

clean_anon() ->
    fun(X) -> X end.

many_args() ->
    fun(A, B, C, D, E, F) -> {A, B, C, D, E, F} end.

branchy_anon() ->
    fun(X) ->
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
        end
    end.

deep_anon() ->
    fun(X) ->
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
        end
    end.
