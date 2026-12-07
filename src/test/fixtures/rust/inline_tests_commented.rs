// A comment between `#[cfg(test)]` and its module does not separate them.

fn production(x: u32) -> u32 {
    // Positive: production code beside the tests.
    x + 4040
}

#[cfg(test)]
// Helpers for the tests below.
mod checks {
    // Negative: the module is compiled only for tests.
    fn expected() -> u32 {
        4141
    }
}

#[cfg(test)]
/// Negative: a documented test module, under a second attribute and a block comment.
#[allow(dead_code)]
/* Shared values. */
mod values {
    fn limit() -> u32 {
        4242
    }
}

#[cfg(test)]
mod plain {}
// Positive: the attribute above belongs to `plain`, not to this module.
mod after_a_test_module {
    fn offset(x: u32) -> u32 {
        x + 4343
    }
}
