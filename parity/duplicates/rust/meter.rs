//! Three readings that were written by copying the one before.

use std::fmt;
use std::io;

pub struct Meter {
    pub name: String,
    pub value: f64,
    pub limit: f64,
}

impl fmt::Display for Meter {
    // What the trait asks for: the same in every type that implements it, and no copy.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.name)
    }
}

impl Meter {
    /// A whole method that the other two types repeat.
    pub fn headroom(&self, margin: f64) -> Option<f64> {
        let ceiling = self.limit * (1.0 - margin);
        if self.value >= ceiling || ceiling <= 0.0 {
            return None;
        }
        Some((ceiling - self.value) / ceiling)
    }
}

/// Differs from the other loaders as a whole; the three statements in the middle do not.
pub fn load_meter(path: &str, name: &str) -> io::Result<Meter> {
    let label = name.trim().to_owned();
    let text = std::fs::read_to_string(path)?;
    let line = text.lines().next().unwrap_or_default();
    let value = line.trim().parse::<f64>().unwrap_or(0.0);
    Ok(Meter {
        name: label,
        value,
        limit: 100.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headroom_is_what_is_left_below_the_margin() {
        let ceiling = 100.0 * (1.0 - 0.1);
        let meter = Meter {
            name: "a".to_owned(),
            value: 45.0,
            limit: 100.0,
        };
        assert_eq!(meter.headroom(0.1), Some((ceiling - 45.0) / ceiling));
    }
}
