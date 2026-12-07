// A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.

// flagged — low: the second case has 11 steps
function flaggedCase(kind: Kind, order: Order): Receipt | undefined {
    switch (kind) {
        case Kind.Simple:
            return ship(order);
        case Kind.Custom:
            prepare(order, Step.S1);
            prepare(order, Step.S2);
            prepare(order, Step.S3);
            prepare(order, Step.S4);
            prepare(order, Step.S5);
            prepare(order, Step.S6);
            prepare(order, Step.S7);
            prepare(order, Step.S8);
            prepare(order, Step.S9);
            prepare(order, Step.S10);
            return ship(order);
        default:
            return undefined;
    }
}

// clean — the second case has exactly 10 steps
function cleanCaseAtTheLimit(kind: Kind, order: Order): Receipt | undefined {
    switch (kind) {
        case Kind.Simple:
            return ship(order);
        case Kind.Custom:
            prepare(order, Step.S1);
            prepare(order, Step.S2);
            prepare(order, Step.S3);
            prepare(order, Step.S4);
            prepare(order, Step.S5);
            prepare(order, Step.S6);
            prepare(order, Step.S7);
            prepare(order, Step.S8);
            prepare(order, Step.S9);
            return ship(order);
        default:
            return undefined;
    }
}

// flagged — medium: the else branch has 16 steps
function flaggedElseBranch(order: Order): Receipt {
    if (order.ready) {
        return ship(order);
    } else {
        prepare(order, Step.S1);
        prepare(order, Step.S2);
        prepare(order, Step.S3);
        prepare(order, Step.S4);
        prepare(order, Step.S5);
        prepare(order, Step.S6);
        prepare(order, Step.S7);
        prepare(order, Step.S8);
        prepare(order, Step.S9);
        prepare(order, Step.S10);
        prepare(order, Step.S11);
        prepare(order, Step.S12);
        prepare(order, Step.S13);
        prepare(order, Step.S14);
        prepare(order, Step.S15);
        return ship(order);
    }
}

// clean — an `if` without an alternative is left to the inversion rule
function cleanOneSided(order: Order): Receipt {
    if (order.ready) {
        prepare(order, Step.S1);
        prepare(order, Step.S2);
        prepare(order, Step.S3);
        prepare(order, Step.S4);
        prepare(order, Step.S5);
        prepare(order, Step.S6);
        prepare(order, Step.S7);
        prepare(order, Step.S8);
        prepare(order, Step.S9);
        prepare(order, Step.S10);
        prepare(order, Step.S11);
        prepare(order, Step.S12);
    }
    return ship(order);
}

// flagged — low: the arrow function has 11 steps
function flaggedArrowFunction(orders: Order[]): void {
    orders.forEach((order) => {
        prepare(order, Step.S1);
        prepare(order, Step.S2);
        prepare(order, Step.S3);
        prepare(order, Step.S4);
        prepare(order, Step.S5);
        prepare(order, Step.S6);
        prepare(order, Step.S7);
        prepare(order, Step.S8);
        prepare(order, Step.S9);
        prepare(order, Step.S10);
        prepare(order, Step.S11);
    });
}
