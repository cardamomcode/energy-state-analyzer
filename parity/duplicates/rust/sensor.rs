//! The third reading.

use std::fmt;
use std::io;

pub struct Sensor {
    pub label: String,
    pub reading: f64,
    pub maximum: f64,
}

impl fmt::Display for Sensor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.label)
    }
}

impl Sensor {
    pub fn headroom(&self, slack: f64) -> Option<f64> {
        let bound = self.maximum * (1.0 - slack);
        if self.reading >= bound || bound <= 0.0 {
            return None;
        }
        Some((bound - self.reading) / bound)
    }
}

pub fn load_sensor(path: &str) -> io::Result<Sensor> {
    let source = std::fs::read_to_string(path)?;
    let first = source.lines().next().unwrap_or_default();
    let reading = first.trim().parse::<f64>().unwrap_or(0.0);
    let maximum = reading.max(1.0) * 2.0;
    Ok(Sensor {
        label: path.to_owned(),
        reading,
        maximum,
    })
}
