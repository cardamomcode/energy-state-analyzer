// A `match` over a type without values has no arms. It is still one path, not none.

enum Never {}

// clean — complexity 1: the empty match adds nothing
fn clean_empty_match(never: Never) -> u8 {
    match never {}
}

// complexity 2: the `if` adds one path, and the empty match takes none away
fn guarded_empty_match(ready: bool, never: Never) -> u8 {
    if ready {
        return 0;
    }
    match never {}
}
