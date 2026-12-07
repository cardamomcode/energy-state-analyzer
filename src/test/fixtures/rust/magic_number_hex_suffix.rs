// The letters `f32` and `f64` at the end of a hexadecimal literal are its digits, not a type
// suffix.

// Positive: 0x1f32 is 7,986 and 0x2f64 is 12,132.
fn hexadecimal_digits(x: u32) -> u32 {
    x + 0x1f32 + 0x2f64
}

// Negative: with the suffix left out these are 1 and 2, which need no name.
fn float_suffixes(x: f32, y: f64) -> f64 {
    f64::from(x + 1f32) + y + 2.0f64
}

// Negative: an integer suffix is one after a hexadecimal literal too.
fn integer_suffixes(x: u32) -> u32 {
    x + 0x1u32 + 0x2_u32
}
