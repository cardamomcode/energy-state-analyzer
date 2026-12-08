// clean — an early return already guards the work
fn clean_early_return(a: bool, b: bool) -> u8 {
    if !a {
        return 0;
    }
    if !b {
        return 0;
    }
    work()
}

// clean — required work follows the nested conditions, so an early return could skip it
fn clean_required_followup(a: bool, b: bool) {
    if a {
        if b {
            process();
        }
    }
    finish();
}

// clean — the fallback value is computed, so the guards would change what it does
fn clean_computed_fallback(a: bool, b: bool) -> u8 {
    if a {
        if b {
            return 1;
        }
    }
    fallback()
}

// clean — an alternative branch ends the chain
fn clean_alternative_branch(a: bool, b: bool) -> u8 {
    if a {
        if b {
            return 1;
        }
    } else {
        return 2;
    }
    0
}

// clean — two levels with required work before them are not terminal
fn clean_two_levels_after_work(a: bool, b: bool) -> u8 {
    prepare();
    if a {
        if b {
            process();
        }
    }
    0
}

// flagged — inversion feedback (medium): two nested conditions, then a plain fallback value
fn flagged_nested_with_tail_value(a: bool, b: bool) -> Option<u8> {
    if a {
        if b {
            return work();
        }
    }
    None
}

// flagged — inversion feedback (medium): three nested conditions with an explicit return fallback
fn flagged_three_guards_with_return(a: bool, b: bool, c: bool) -> u8 {
    if a {
        if b {
            if c {
                return 1;
            }
        }
    }
    return 0;
}

// flagged — inversion feedback (medium): nested conditions that end the function
fn flagged_implicit_fallthrough(a: bool, b: bool) {
    if a {
        if b {
            process();
        }
    }
}

// flagged — inversion feedback (medium): one condition holds most of the function
fn flagged_dominant_if(x: i32) -> i32 {
    if x > 0 {
        let a = 1;
        let b = 2;
        let c = 3;
        let d = a + b + c;
        return d * x;
    }
    0
}
