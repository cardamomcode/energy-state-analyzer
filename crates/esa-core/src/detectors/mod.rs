//! # Detectors
//!
//! Each detector is a pure function from one parsed document to the findings of one rule family.

pub mod callables;
pub mod cognitive;
pub mod cyclomatic;
pub mod nesting;
pub mod parameter_count;
#[cfg(test)]
pub mod test_support;
