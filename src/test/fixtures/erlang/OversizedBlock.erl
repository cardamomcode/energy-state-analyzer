-module(oversized_block).

%% A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
%% and more than 25 at high.

%% flagged — low: the second clause has 11 steps
flagged_clause(Kind, Order) ->
    case Kind of
        simple -> ship(Order);
        custom ->
            prepare(Order, step_1),
            prepare(Order, step_2),
            prepare(Order, step_3),
            prepare(Order, step_4),
            prepare(Order, step_5),
            prepare(Order, step_6),
            prepare(Order, step_7),
            prepare(Order, step_8),
            prepare(Order, step_9),
            prepare(Order, step_10),
            ship(Order);
        _ -> undefined
    end.

%% clean — the second clause has exactly 10 steps
clean_clause_at_the_limit(Kind, Order) ->
    case Kind of
        simple -> ship(Order);
        custom ->
            prepare(Order, step_1),
            prepare(Order, step_2),
            prepare(Order, step_3),
            prepare(Order, step_4),
            prepare(Order, step_5),
            prepare(Order, step_6),
            prepare(Order, step_7),
            prepare(Order, step_8),
            prepare(Order, step_9),
            ship(Order);
        _ -> undefined
    end.

%% flagged — medium: the second clause has 16 steps
flagged_medium(Kind, Order) ->
    case Kind of
        simple -> ship(Order);
        _ ->
            prepare(Order, step_1),
            prepare(Order, step_2),
            prepare(Order, step_3),
            prepare(Order, step_4),
            prepare(Order, step_5),
            prepare(Order, step_6),
            prepare(Order, step_7),
            prepare(Order, step_8),
            prepare(Order, step_9),
            prepare(Order, step_10),
            prepare(Order, step_11),
            prepare(Order, step_12),
            prepare(Order, step_13),
            prepare(Order, step_14),
            prepare(Order, step_15),
            ship(Order)
    end.

%% flagged — low: the fun has 11 steps
flagged_fun(Orders) ->
    lists:foreach(
        fun(Order) ->
            prepare(Order, step_1),
            prepare(Order, step_2),
            prepare(Order, step_3),
            prepare(Order, step_4),
            prepare(Order, step_5),
            prepare(Order, step_6),
            prepare(Order, step_7),
            prepare(Order, step_8),
            prepare(Order, step_9),
            prepare(Order, step_10),
            ship(Order)
        end,
        Orders
    ).

%% flagged — low: the protected block has 11 steps
flagged_protected_block(Order) ->
    try
        prepare(Order, step_1),
        prepare(Order, step_2),
        prepare(Order, step_3),
        prepare(Order, step_4),
        prepare(Order, step_5),
        prepare(Order, step_6),
        prepare(Order, step_7),
        prepare(Order, step_8),
        prepare(Order, step_9),
        prepare(Order, step_10),
        prepare(Order, step_11)
    catch
        error:_ -> hold(Order)
    end.

%% flagged — medium: the handler has 16 steps
flagged_handler(Order) ->
    try
        ship(Order)
    catch
        error:_ ->
            recover(Order, step_1),
            recover(Order, step_2),
            recover(Order, step_3),
            recover(Order, step_4),
            recover(Order, step_5),
            recover(Order, step_6),
            recover(Order, step_7),
            recover(Order, step_8),
            recover(Order, step_9),
            recover(Order, step_10),
            recover(Order, step_11),
            recover(Order, step_12),
            recover(Order, step_13),
            recover(Order, step_14),
            recover(Order, step_15),
            recover(Order, step_16)
    end.

%% flagged — low: the cleanup block has 11 steps
flagged_cleanup(Order) ->
    try
        ship(Order)
    after
        release(Order, step_1),
        release(Order, step_2),
        release(Order, step_3),
        release(Order, step_4),
        release(Order, step_5),
        release(Order, step_6),
        release(Order, step_7),
        release(Order, step_8),
        release(Order, step_9),
        release(Order, step_10),
        release(Order, step_11)
    end.

%% clean — every block of the boundary is short
clean_boundary(Order) ->
    try
        prepare(Order, step_1),
        ship(Order)
    catch
        error:_ -> hold(Order)
    after
        release(Order, step_1)
    end.
