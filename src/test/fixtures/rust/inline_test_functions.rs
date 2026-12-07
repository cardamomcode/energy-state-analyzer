// flagged — magic number: production code beside test functions is judged as usual
fn production_number(value: i32) -> bool {
    value == 37
}

fn production_string(value: &str) -> bool {
    value == "single"
}

// clean — not flagged by magic or opaque boolean: a test function beside production code states the values it expects
#[test]
fn checks_beside_production() {
    assert_eq!(production_number(4242), false);
    assert!(production_string("expected") || production_string("expected"));
    record(1, true);
}

// clean — not flagged: a function compiled only for tests
#[cfg(test)]
fn test_helper(value: i32) -> bool {
    value == 4343
}

// flagged — magic number: an attribute that is not a test attribute changes nothing
#[inline]
fn production_inlined(value: i32) -> bool {
    value == 4444
}
