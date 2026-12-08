// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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

// clean — the inversion rule reports a condition around most of a function, and the block is left to it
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

// flagged — low: the body of the loop has 11 steps
function flaggedLoop(orders: Order[]): void {
    for (const order of orders) {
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
    }
}

// clean — the body of the loop has exactly 10 steps
function cleanLoopAtTheLimit(orders: Order[]): void {
    for (const order of orders) {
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
    }
}

// flagged — low: the protected block has 11 steps
function flaggedProtectedBlock(order: Order): void {
    try {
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
    } catch (failure) {
        hold(order);
    }
}

// flagged — medium: the handler has 16 steps
function flaggedHandler(order: Order): void {
    try {
        ship(order);
    } catch (failure) {
        recover(order, Step.S1);
        recover(order, Step.S2);
        recover(order, Step.S3);
        recover(order, Step.S4);
        recover(order, Step.S5);
        recover(order, Step.S6);
        recover(order, Step.S7);
        recover(order, Step.S8);
        recover(order, Step.S9);
        recover(order, Step.S10);
        recover(order, Step.S11);
        recover(order, Step.S12);
        recover(order, Step.S13);
        recover(order, Step.S14);
        recover(order, Step.S15);
        recover(order, Step.S16);
    }
}

// flagged — low: the cleanup block has 11 steps
function flaggedCleanup(order: Order): void {
    try {
        ship(order);
    } finally {
        release(order, Step.S1);
        release(order, Step.S2);
        release(order, Step.S3);
        release(order, Step.S4);
        release(order, Step.S5);
        release(order, Step.S6);
        release(order, Step.S7);
        release(order, Step.S8);
        release(order, Step.S9);
        release(order, Step.S10);
        release(order, Step.S11);
    }
}

// clean — every block of the boundary is short
function cleanBoundary(order: Order): void {
    try {
        prepare(order, Step.S1);
        ship(order);
    } catch (failure) {
        hold(order);
    } finally {
        release(order, Step.S1);
    }
}

// flagged — low: the body of the condition has 11 steps, and the function does more around it
function flaggedCondition(order: Order): Receipt {
    register(order);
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
    }
    archive(order);
    return ship(order);
}

// clean — the name of a retired rule still marks a deliberate exception
function cleanSuppressedByARetiredName(order: Order): void {
    try {
        ship(order);
    } catch (failure) { // esa-ignore: oversized-recovery-block
        recover(order, Step.S1);
        recover(order, Step.S2);
        recover(order, Step.S3);
        recover(order, Step.S4);
        recover(order, Step.S5);
        recover(order, Step.S6);
        recover(order, Step.S7);
        recover(order, Step.S8);
        recover(order, Step.S9);
        recover(order, Step.S10);
        recover(order, Step.S11);
        recover(order, Step.S12);
        recover(order, Step.S13);
        recover(order, Step.S14);
        recover(order, Step.S15);
        recover(order, Step.S16);
    }
}
