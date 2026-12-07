// A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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

// clean — an `if` without an alternative is left to the inversion rule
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
