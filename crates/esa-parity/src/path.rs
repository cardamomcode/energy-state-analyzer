//! # Path
//!
//! The one path type the harness passes between its stages: a relative path that cannot leave the
//! directory it is joined to. Manifest entries, `--only`, and analyzer-reported file paths are all
//! parsed into it at the boundary where they enter.

use std::fmt;
use std::path::{Component, Path};
use std::str::FromStr;

use serde::Deserialize;

/// A slash-separated path that stays inside the directory it is joined to.
///
/// invariant: relative, with no `..` component and no backslash — joining it to a directory names
/// that directory or something beneath it. Analyzer-reported file paths pass through this type
/// before they become golden file names, so a report cannot make the harness write elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct RelativePath(String);

impl RelativePath {
    /// The directory itself: the default scan target of a case.
    pub fn current_dir() -> Self {
        Self(".".to_owned())
    }

    /// The path as slash-separated text, as passed to the analyzer and used in document names.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RelativePath {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let stays_inside = Path::new(&text)
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        if !text.is_empty() && !text.contains('\\') && stays_inside {
            Ok(Self(text))
        } else {
            Err(format!(
                "path {text:?} must be relative, slash-separated, and free of '..'"
            ))
        }
    }
}

impl FromStr for RelativePath {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::try_from(text.to_owned())
    }
}

impl fmt::Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_escapes_its_directory_is_rejected() {
        for escaping in ["../x", "a/../../x", "/etc", "", "a\\b"] {
            assert!(escaping.parse::<RelativePath>().is_err(), "{escaping:?}");
        }
        assert!("python/coherence/a.py".parse::<RelativePath>().is_ok());
    }
}
