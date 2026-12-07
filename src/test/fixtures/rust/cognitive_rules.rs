fn matchArmNested(value: i32, enabled: bool) -> i32 {
    match value {
        0 => {
            if enabled { check(); }
            2
        },
        _ => 1,
    }
}

fn matchArmPlain(value: i32) -> i32 {
    match value {
        0 => 2,
        _ => 1,
    }
}

// closureBody: cognitive score 2; what is inside a closure is a level deeper for the function around it.
fn closureBody(ready: bool) {
    let action = || { if ready { deliver(); } };
    action();
}

// emptyClosure: cognitive score 0.
fn emptyClosure() {
    let action = || deliver();
    action();
}

// closureNested: cognitive score 5, as the same callback scores in every other language.
fn closureNested(items: &[i32]) {
    items.iter().for_each(|item| {
        if *item > 0 {
            if *item > 1 { consume(item); }
        }
    });
}
