//! # Threshold flags
//!
//! The command line's threshold overrides for one measure, applied over the thresholds a
//! configuration file or the defaults supply.

use esa_core::options::Thresholds;

/// The `--medium-<measure>` and `--high-<measure>` flags of one measure, each absent when not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThresholdFlags {
    pub medium: Option<i64>,
    pub high: Option<i64>,
}

impl ThresholdFlags {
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
