-module(flat_arms).

%% A `case` whose clauses each name a case and hand over is a table: its flat clauses are one outcome.

%% clean — complexity 1: twelve flat clauses, among them a call, a tuple, and parentheses
clean_lookup_table(Kind) ->
    case Kind of
        alpha -> "alpha";
        bravo -> label(Kind);
        charlie -> {short, "c"};
        delta -> (label(Kind));
        echo -> "echo";
        foxtrot -> "foxtrot";
        golf -> "golf";
        hotel -> "hotel";
        india -> "india";
        juliet -> "juliet";
        kilo -> "kilo";
        _ -> undefined
    end.

%% flagged — complexity 12: every clause has two steps, so every clause is an outcome
flagged_working_clauses(Kind) ->
    case Kind of
        alpha ->
            Text = label(Kind),
            trim(Text);
        bravo ->
            Text = label(Kind),
            trim(Text);
        charlie ->
            Text = label(Kind),
            trim(Text);
        delta ->
            Text = label(Kind),
            trim(Text);
        echo ->
            Text = label(Kind),
            trim(Text);
        foxtrot ->
            Text = label(Kind),
            trim(Text);
        golf ->
            Text = label(Kind),
            trim(Text);
        hotel ->
            Text = label(Kind),
            trim(Text);
        india ->
            Text = label(Kind),
            trim(Text);
        juliet ->
            Text = label(Kind),
            trim(Text);
        kilo ->
            Text = label(Kind),
            trim(Text);
        _ ->
            Text = label(Kind),
            trim(Text)
    end.

%% clean — complexity 3: ten flat clauses, a guarded clause, and a clause of two steps
clean_mostly_flat(Kind, Ready) ->
    case Kind of
        alpha -> "alpha";
        bravo -> "bravo";
        charlie -> "charlie";
        delta -> "delta";
        echo -> "echo";
        foxtrot -> "foxtrot";
        golf -> "golf";
        hotel -> "hotel";
        india -> "india";
        juliet -> "juliet";
        kilo when Ready -> "kilo";
        _ ->
            record(Kind),
            "waiting"
    end.
