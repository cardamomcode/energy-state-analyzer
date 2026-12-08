// A block is measured in steps. More than 10 is reported at low energy, more than 15 at medium,
// and more than 25 at high.

// flagged — low: the second arm has 11 steps
fn flagged_arm(kind: Kind, order: &Order) -> Option<Receipt> {
    match kind {
        Kind::Simple => ship(order),
        Kind::Custom => {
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
            ship(order)
        }
        _ => None,
    }
}

// clean — the second arm has exactly 10 steps
fn clean_arm_at_the_limit(kind: Kind, order: &Order) -> Option<Receipt> {
    match kind {
        Kind::Simple => ship(order),
        Kind::Custom => {
            prepare(order, Step::S1);
            prepare(order, Step::S2);
            prepare(order, Step::S3);
            prepare(order, Step::S4);
            prepare(order, Step::S5);
            prepare(order, Step::S6);
            prepare(order, Step::S7);
            prepare(order, Step::S8);
            prepare(order, Step::S9);
            ship(order)
        }
        _ => None,
    }
}

// flagged — medium: the else branch has 16 steps
fn flagged_else_branch(order: &Order) -> Option<Receipt> {
    if order.ready {
        ship(order)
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
        ship(order)
    }
}

// flagged — high: the else branch has 26 steps
fn flagged_high(order: &Order) -> Option<Receipt> {
    if order.ready {
        ship(order)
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
        prepare(order, Step::S16);
        prepare(order, Step::S17);
        prepare(order, Step::S18);
        prepare(order, Step::S19);
        prepare(order, Step::S20);
        prepare(order, Step::S21);
        prepare(order, Step::S22);
        prepare(order, Step::S23);
        prepare(order, Step::S24);
        prepare(order, Step::S25);
        ship(order)
    }
}

// flagged — low: the body of the condition has 12 steps
fn flagged_one_sided(order: &Order) -> Option<Receipt> {
    if order.ready {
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
    ship(order)
}

// flagged — low: the closure has 11 steps
fn flagged_closure(orders: &[Order]) {
    orders.iter().for_each(|order| {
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

// clean — one expression is one step, however many lines it is broken over
fn clean_long_expression(kind: Kind, order: &Order) -> Option<Receipt> {
    match kind {
        Kind::Simple => ship(order),
        _ => order
            .with(Step::S1)
            .with(Step::S2)
            .with(Step::S3)
            .with(Step::S4)
            .with(Step::S5)
            .with(Step::S6)
            .with(Step::S7)
            .with(Step::S8)
            .with(Step::S9)
            .with(Step::S10)
            .with(Step::S11)
            .with(Step::S12)
            .ship(),
    }
}

// flagged — low: the body of the loop has 11 steps
fn flagged_loop(orders: &[Order]) {
    for order in orders {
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
fn clean_loop_at_the_limit(orders: &[Order]) {
    for order in orders {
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

// flagged — low: the body of the condition has 11 steps, and the function does more around it
fn flagged_condition(order: &Order) -> Option<Receipt> {
    register(order);
    if order.ready {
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
    ship(order)
}

// clean — a match whose arms only hand over is one step of the loop
fn clean_table_in_a_loop(orders: &[Order]) {
    for order in orders {
        match order.kind {
            Kind::K1 => handle_1(order),
            Kind::K2 => handle_2(order),
            Kind::K3 => handle_3(order),
            Kind::K4 => handle_4(order),
            Kind::K5 => handle_5(order),
            Kind::K6 => handle_6(order),
            Kind::K7 => handle_7(order),
            Kind::K8 => handle_8(order),
            Kind::K9 => handle_9(order),
            Kind::K10 => handle_10(order),
            Kind::K11 => handle_11(order),
            Kind::K12 => handle_12(order),
        }
    }
}
