// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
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

// clean — the inversion rule reports a condition around most of a function, and the block is left to it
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

// flagged — low: the body of the loop has 11 steps
void flagged_loop(std::vector<Order>& orders) {
    for (auto& order : orders) {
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
    }
}

// clean — the body of the loop has exactly 10 steps
void clean_loop_at_the_limit(std::vector<Order>& orders) {
    for (auto& order : orders) {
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
    }
}

// flagged — low: the protected block has 11 steps
void flagged_protected_block(Order& order) {
    try {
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
    } catch (const Failure& failure) {
        hold(order);
    }
}

// flagged — medium: the handler has 16 steps
void flagged_handler(Order& order) {
    try {
        ship(order);
    } catch (const Failure& failure) {
        recover(order, Step::S1);
        recover(order, Step::S2);
        recover(order, Step::S3);
        recover(order, Step::S4);
        recover(order, Step::S5);
        recover(order, Step::S6);
        recover(order, Step::S7);
        recover(order, Step::S8);
        recover(order, Step::S9);
        recover(order, Step::S10);
        recover(order, Step::S11);
        recover(order, Step::S12);
        recover(order, Step::S13);
        recover(order, Step::S14);
        recover(order, Step::S15);
        recover(order, Step::S16);
    }
}

// clean — every block of the boundary is short
void clean_boundary(Order& order) {
    try {
        prepare(order, Step::S1);
        ship(order);
    } catch (const Failure& failure) {
        hold(order);
    }
}

// flagged — low: the body of the condition has 11 steps, and the function does more around it
Receipt flagged_condition(Order& order) {
    register_order(order);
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
    }
    archive(order);
    return ship(order);
}
