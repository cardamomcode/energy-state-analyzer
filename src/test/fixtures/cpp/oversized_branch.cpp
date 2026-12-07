// A branch is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.

// flagged — low: the second case has 11 steps
Receipt flagged_case(Kind kind, Order& order) {
    switch (kind) {
        case Kind::Simple:
            return ship(order);
        case Kind::Custom:
            prepare(order, Step::S1);
            prepare(order, Step::S2);
            prepare(order, Step::S3);
            prepare(order, Step::S4);
            prepare(order, Step::S5);
            prepare(order, Step::S6);
            prepare(order, Step::S7);
            prepare(order, Step::S8);
            prepare(order, Step::S9);
            prepare(order, Step::S10);
            return ship(order);
        default:
            return Receipt{};
    }
}

// clean — the second case has exactly 10 steps
Receipt clean_case_at_the_limit(Kind kind, Order& order) {
    switch (kind) {
        case Kind::Simple:
            return ship(order);
        case Kind::Custom:
            prepare(order, Step::S1);
            prepare(order, Step::S2);
            prepare(order, Step::S3);
            prepare(order, Step::S4);
            prepare(order, Step::S5);
            prepare(order, Step::S6);
            prepare(order, Step::S7);
            prepare(order, Step::S8);
            prepare(order, Step::S9);
            return ship(order);
        default:
            return Receipt{};
    }
}

// flagged — medium: the else branch has 16 steps
Receipt flagged_else_branch(Order& order) {
    if (order.ready) {
        return ship(order);
    } else {
        prepare(order, Step::S1);
        prepare(order, Step::S2);
        prepare(order, Step::S3);
        prepare(order, Step::S4);
        prepare(order, Step::S5);
        prepare(order, Step::S6);
        prepare(order, Step::S7);
        prepare(order, Step::S8);
        prepare(order, Step::S9);
        prepare(order, Step::S10);
        prepare(order, Step::S11);
        prepare(order, Step::S12);
        prepare(order, Step::S13);
        prepare(order, Step::S14);
        prepare(order, Step::S15);
        return ship(order);
    }
}

// clean — an `if` without an alternative is left to the inversion rule
Receipt clean_one_sided(Order& order) {
    if (order.ready) {
        prepare(order, Step::S1);
        prepare(order, Step::S2);
        prepare(order, Step::S3);
        prepare(order, Step::S4);
        prepare(order, Step::S5);
        prepare(order, Step::S6);
        prepare(order, Step::S7);
        prepare(order, Step::S8);
        prepare(order, Step::S9);
        prepare(order, Step::S10);
        prepare(order, Step::S11);
        prepare(order, Step::S12);
    }
    return ship(order);
}

// flagged — low: the lambda has 11 steps
void flagged_lambda(std::vector<Order>& orders) {
    std::for_each(orders.begin(), orders.end(), [](Order& order) {
        prepare(order, Step::S1);
        prepare(order, Step::S2);
        prepare(order, Step::S3);
        prepare(order, Step::S4);
        prepare(order, Step::S5);
        prepare(order, Step::S6);
        prepare(order, Step::S7);
        prepare(order, Step::S8);
        prepare(order, Step::S9);
        prepare(order, Step::S10);
        prepare(order, Step::S11);
    });
}
