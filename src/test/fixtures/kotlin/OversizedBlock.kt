// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.

// flagged — low: the second entry has 11 steps
fun flaggedEntry(kind: Kind, order: Order): Receipt? {
    return when (kind) {
        Kind.SIMPLE -> ship(order)
        Kind.CUSTOM -> {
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
            ship(order)
        }
        else -> null
    }
}

// clean — the second entry has exactly 10 steps
fun cleanEntryAtTheLimit(kind: Kind, order: Order): Receipt? {
    return when (kind) {
        Kind.SIMPLE -> ship(order)
        Kind.CUSTOM -> {
            prepare(order, Step.S1)
            prepare(order, Step.S2)
            prepare(order, Step.S3)
            prepare(order, Step.S4)
            prepare(order, Step.S5)
            prepare(order, Step.S6)
            prepare(order, Step.S7)
            prepare(order, Step.S8)
            prepare(order, Step.S9)
            ship(order)
        }
        else -> null
    }
}

// flagged — medium: the else branch has 16 steps
fun flaggedElseBranch(order: Order): Receipt {
    if (order.ready) {
        return ship(order)
    } else {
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
        prepare(order, Step.S13)
        prepare(order, Step.S14)
        prepare(order, Step.S15)
        return ship(order)
    }
}

// clean — the inversion rule reports a condition around most of a function, and the block is left to it
fun cleanOneSided(order: Order): Receipt {
    if (order.ready) {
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
    }
    return ship(order)
}

// flagged — low: a lambda passed inside the parentheses is an anonymous function of 11 steps
fun flaggedPassedLambda(orders: List<Order>) {
    orders.forEach({ order ->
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
    })
}

// clean — a trailing lambda reads as the body of what is called, like the block of a loop
fun cleanTrailingLambda(orders: List<Order>) {
    orders.forEach { order ->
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
    }
}

// flagged — low: the body of the loop has 11 steps
fun flaggedLoop(orders: List<Order>) {
    for (order in orders) {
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
    }
}

// clean — the body of the loop has exactly 10 steps
fun cleanLoopAtTheLimit(orders: List<Order>) {
    for (order in orders) {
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
    }
}

// flagged — low: the protected block has 11 steps
fun flaggedProtectedBlock(order: Order) {
    try {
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
    } catch (failure: Failure) {
        hold(order)
    }
}

// flagged — medium: the handler has 16 steps
fun flaggedHandler(order: Order) {
    try {
        ship(order)
    } catch (failure: Failure) {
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
    }
}

// flagged — low: the cleanup block has 11 steps
fun flaggedCleanup(order: Order) {
    try {
        ship(order)
    } finally {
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
    }
}

// clean — every block of the boundary is short
fun cleanBoundary(order: Order) {
    try {
        prepare(order, Step.S1)
        ship(order)
    } catch (failure: Failure) {
        hold(order)
    } finally {
        release(order, Step.S1)
    }
}

// flagged — low: the body of the condition has 11 steps, and the function does more around it
fun flaggedCondition(order: Order): Receipt {
    register(order)
    if (order.ready) {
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
    }
    archive(order)
    return ship(order)
}

// clean — a `when` whose entries only hand over is one step of the loop
fun cleanTableInALoop(orders: List<Order>) {
    for (order in orders) {
        when (order.kind) {
            Kind.K1 -> handle1(order)
            Kind.K2 -> handle2(order)
            Kind.K3 -> handle3(order)
            Kind.K4 -> handle4(order)
            Kind.K5 -> handle5(order)
            Kind.K6 -> handle6(order)
            Kind.K7 -> handle7(order)
            Kind.K8 -> handle8(order)
            Kind.K9 -> handle9(order)
            Kind.K10 -> handle10(order)
            Kind.K11 -> handle11(order)
            Kind.K12 -> handle12(order)
        }
    }
}
