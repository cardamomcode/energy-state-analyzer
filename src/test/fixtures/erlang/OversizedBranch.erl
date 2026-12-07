-module(oversized_branch).

%% A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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
