//! # Threshold flags
//!
//! The command line's threshold overrides for one measure, applied over the thresholds a
//! configuration file or the defaults supply.

use esa_core::options::Thresholds;

/// The measures that have threshold flags, by the name each has in a flag, in alphabetical order.
pub const MEASURES: [&str; 4] = ["cognitive", "cyclomatic", "nesting", "parameter-count"];
/// The two boundaries of a measure, in alphabetical order.
const BOUNDARIES: [&str; 2] = ["high", "medium"];

/// The name of every threshold flag, without its `--`: all `high-` flags, then all `medium-`
/// flags, each in the order of `MEASURES`. An invalid value is reported for the first of these.
pub fn names() -> Vec<String> {
    BOUNDARIES
        .iter()
        .flat_map(|boundary| {
            MEASURES
                .iter()
                .map(move |measure| format!("{boundary}-{measure}"))
        })
        .collect()
}

/// The `--medium-<measure>` and `--high-<measure>` flags of one measure, each absent when not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThresholdFlags {
    pub medium: Option<i64>,
    pub high: Option<i64>,
}

impl ThresholdFlags {
    /// The flags of `measure`, each as `value_of` reads it from the flag's name.
    pub fn of(measure: &str, value_of: impl Fn(&str) -> Option<i64>) -> Self {
        Self {
            medium: value_of(&format!("medium-{measure}")),
            high: value_of(&format!("high-{measure}")),
        }
    }

    /// These flags over `base`: a flag that was given replaces the boundary it names.
    pub fn over(self, base: Thresholds) -> Thresholds {
        Thresholds {
            medium: self.medium.unwrap_or(base.medium),
            high: self.high.unwrap_or(base.high),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_measure_has_a_high_and_a_medium_flag_and_the_usage_names_them() {
        let names = names();
        assert_eq!(names.len(), 2 * MEASURES.len());
        assert_eq!(names[0], "high-cognitive");
        assert_eq!(names[MEASURES.len()], "medium-cognitive");
        for name in names {
            assert!(crate::USAGE.contains(&format!("--{name} N")), "{name}");
        }
    }

    #[test]
    fn a_given_flag_replaces_only_the_boundary_it_names() {
        let base = Thresholds { medium: 3, high: 5 };

        assert_eq!(ThresholdFlags::default().over(base), base);
        assert_eq!(
            ThresholdFlags {
                medium: None,
                high: Some(9)
            }
            .over(base),
            Thresholds { medium: 3, high: 9 }
        );
    }
}
