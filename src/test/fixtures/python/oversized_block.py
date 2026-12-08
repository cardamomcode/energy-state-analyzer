# A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
# and more than 25 at high.


# flagged — low: the second case has 11 steps
def flagged_arm(kind, order):
    match kind:
        case Kind.SIMPLE:
            return ship(order)
        case Kind.CUSTOM:
            prepare(order, Step.S1)
            prepare(order, Step.S2)
            prepare(order, Step.S3)
            prepare(order, Step.S4)
            prepare(order, Step.S5)
            prepare(order, Step.S6)
            prepare(order, Step.S7)
            prepare(order, Step.S8)
            prepare(order, Step.S9)
            prepare(order, Step.S10)
            return ship(order)
        case _:
            return None


# clean — the second case has exactly 10 steps
def clean_arm_at_the_limit(kind, order):
    match kind:
        case Kind.SIMPLE:
            return ship(order)
        case Kind.CUSTOM:
            prepare(order, Step.S1)
            prepare(order, Step.S2)
            prepare(order, Step.S3)
            prepare(order, Step.S4)
            prepare(order, Step.S5)
            prepare(order, Step.S6)
            prepare(order, Step.S7)
            prepare(order, Step.S8)
            prepare(order, Step.S9)
            return ship(order)
        case _:
            return None


# flagged — medium: the else branch has 16 steps, counting the 3 inside its loop
def flagged_else_branch(order):
    if order.ready:
        return ship(order)
    else:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)
        prepare(order, Step.S11)
        for line in order.lines:
            check(line, Step.S1)
            check(line, Step.S2)
            check(line, Step.S3)
        return ship(order)


# clean — the inversion rule reports a condition around most of a function, and the block is left to it
def clean_one_sided(order):
    if order.ready:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)
        prepare(order, Step.S11)
        prepare(order, Step.S12)
    return ship(order)


# flagged once — low: of two oversized blockes inside one another, only the outer is reported
def flagged_outermost_only(kind, order):
    match kind:
        case Kind.CUSTOM:
            if order.ready:
                prepare(order, Step.S1)
                prepare(order, Step.S2)
                prepare(order, Step.S3)
                prepare(order, Step.S4)
                prepare(order, Step.S5)
                prepare(order, Step.S6)
                prepare(order, Step.S7)
                prepare(order, Step.S8)
                prepare(order, Step.S9)
                prepare(order, Step.S10)
                prepare(order, Step.S11)
            else:
                hold(order)
            return ship(order)
        case _:
            return None


# clean — a function defined in a branch is one step and is not looked into
def clean_nested_function(order):
    if order.ready:
        def action():
            prepare(order, Step.S1)
            prepare(order, Step.S2)
            prepare(order, Step.S3)
            prepare(order, Step.S4)
            prepare(order, Step.S5)
            prepare(order, Step.S6)
            prepare(order, Step.S7)
            prepare(order, Step.S8)
            prepare(order, Step.S9)
            prepare(order, Step.S10)
            prepare(order, Step.S11)
            prepare(order, Step.S12)

        return run(action)
    else:
        return hold(order)


# flagged — low: the body of the loop has 11 steps
def flagged_loop(orders):
    for order in orders:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)
        prepare(order, Step.S11)


# clean — the body of the loop has exactly 10 steps
def clean_loop_at_the_limit(orders):
    for order in orders:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)


# flagged — low: the protected block has 11 steps
def flagged_protected_block(order):
    try:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)
        prepare(order, Step.S11)
    except Failure:
        hold(order)


# flagged — medium: the handler has 16 steps
def flagged_handler(order):
    try:
        ship(order)
    except Failure:
        recover(order, Step.S1)
        recover(order, Step.S2)
        recover(order, Step.S3)
        recover(order, Step.S4)
        recover(order, Step.S5)
        recover(order, Step.S6)
        recover(order, Step.S7)
        recover(order, Step.S8)
        recover(order, Step.S9)
        recover(order, Step.S10)
        recover(order, Step.S11)
        recover(order, Step.S12)
        recover(order, Step.S13)
        recover(order, Step.S14)
        recover(order, Step.S15)
        recover(order, Step.S16)


# flagged — low: the cleanup block has 11 steps
def flagged_cleanup(order):
    try:
        ship(order)
    finally:
        release(order, Step.S1)
        release(order, Step.S2)
        release(order, Step.S3)
        release(order, Step.S4)
        release(order, Step.S5)
        release(order, Step.S6)
        release(order, Step.S7)
        release(order, Step.S8)
        release(order, Step.S9)
        release(order, Step.S10)
        release(order, Step.S11)


# clean — every block of the boundary is short
def clean_boundary(order):
    try:
        prepare(order, Step.S1)
        ship(order)
    except Failure:
        hold(order)
    finally:
        release(order, Step.S1)


# flagged — low: the body of the condition has 11 steps, and the function does more around it
def flagged_condition(order):
    register(order)
    if order.ready:
        prepare(order, Step.S1)
        prepare(order, Step.S2)
        prepare(order, Step.S3)
        prepare(order, Step.S4)
        prepare(order, Step.S5)
        prepare(order, Step.S6)
        prepare(order, Step.S7)
        prepare(order, Step.S8)
        prepare(order, Step.S9)
        prepare(order, Step.S10)
        prepare(order, Step.S11)
    archive(order)
    return ship(order)


# clean — a match whose cases only hand over is one step of the loop
def clean_table_in_a_loop(orders):
    for order in orders:
        match order.kind:
            case Kind.K1:
                handle_1(order)
            case Kind.K2:
                handle_2(order)
            case Kind.K3:
                handle_3(order)
            case Kind.K4:
                handle_4(order)
            case Kind.K5:
                handle_5(order)
            case Kind.K6:
                handle_6(order)
            case Kind.K7:
                handle_7(order)
            case Kind.K8:
                handle_8(order)
            case Kind.K9:
                handle_9(order)
            case Kind.K10:
                handle_10(order)
            case Kind.K11:
                handle_11(order)
            case Kind.K12:
                handle_12(order)


# clean — the name of a retired rule still marks a deliberate exception
def clean_suppressed_by_a_retired_name(order):
    try:
        ship(order)
    except Failure:  # esa-ignore: oversized-recovery-block
        recover(order, Step.S1)
        recover(order, Step.S2)
        recover(order, Step.S3)
        recover(order, Step.S4)
        recover(order, Step.S5)
        recover(order, Step.S6)
        recover(order, Step.S7)
        recover(order, Step.S8)
        recover(order, Step.S9)
        recover(order, Step.S10)
        recover(order, Step.S11)
        recover(order, Step.S12)
        recover(order, Step.S13)
        recover(order, Step.S14)
        recover(order, Step.S15)
        recover(order, Step.S16)
