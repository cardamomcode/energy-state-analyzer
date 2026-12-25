//! The second reading.

use std::fmt;
use std::io;

pub struct Gauge {
    pub title: String,
    pub level: f64,
    pub capacity: f64,
}

impl fmt::Display for Gauge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.title)
    }
}

impl Gauge {
    pub fn headroom(&self, reserve: f64) -> Option<f64> {
        let top = self.capacity * (1.0 - reserve);
        if self.level >= top || top <= 0.0 {
            return None;
        }
        Some((top - self.level) / top)
    }
}

pub fn load_gauge(path: &str, capacity: f64) -> io::Result<Gauge> {
    let text = std::fs::read_to_string(path)?;
    let line = text.lines().next().unwrap_or_default();
    let level = line.trim().parse::<f64>().unwrap_or(0.0);
    if level > capacity {
        return Err(io::Error::other("the level is above the capacity"));
    }
    Ok(Gauge {
        title: path.to_owned(),
        level,
        capacity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headroom_is_what_is_left_below_the_reserve() {
        let top = 100.0 * (1.0 - 0.1);
        let gauge = Gauge {
            title: "a".to_owned(),
            level: 45.0,
            capacity: 100.0,
        };
        assert_eq!(gauge.headroom(0.1), Some((top - 45.0) / top));
    }
}
