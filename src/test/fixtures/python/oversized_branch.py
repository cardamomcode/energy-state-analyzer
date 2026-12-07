# A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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


# clean — an `if` without an alternative is left to the inversion rule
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


# flagged once — low: of two oversized branches inside one another, only the outer is reported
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
