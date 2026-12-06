//! # Manifest
//!
//! The case manifest (`parity/cases.json`) lists the analyzer runs whose output is pinned by golden
//! files. Parsing it yields values that are already safe to use as directory names and as paths
//! below the repository root, so later stages never re-check them.

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;

use crate::path::RelativePath;

/// The name of one case, also the name of its directory under `parity/golden/`.
///
/// invariant: non-empty and made only of ASCII lowercase letters, digits, and `-` — a name can
/// therefore never leave the golden directory or collide with another case on a case-insensitive
/// file system.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct CaseName(String);

impl CaseName {
    /// The name as text, for display and for building the golden directory path.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CaseName {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if !text.is_empty() && text.chars().all(allowed) {
            Ok(Self(text))
        } else {
            Err(format!(
                "case name {text:?} must be non-empty lowercase letters, digits, and '-'"
            ))
        }
    }
}

impl fmt::Display for CaseName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The analyzer's `--report` formats. The format decides how a run's output is split into golden
/// documents (see `snapshot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Md,
    Human,
    Sarif,
}

impl ReportFormat {
    /// The value passed to the analyzer's `--report` flag.
    pub fn flag_value(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Md => "md",
            Self::Human => "human",
            Self::Sarif => "sarif",
        }
    }
}

/// One pinned analyzer run: scan `paths` from inside `corpus` with `args`, reporting as `report`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: CaseName,
    /// Directory, relative to the repository root, the analyzer runs in.
    pub corpus: RelativePath,
    /// Scan targets relative to `corpus`.
    #[serde(default = "default_paths")]
    pub paths: Vec<RelativePath>,
    pub report: ReportFormat,
    /// Extra analyzer flags, such as `--include-test-files`.
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_paths() -> Vec<RelativePath> {
    vec![RelativePath::current_dir()]
}

/// Every case of the manifest, in file order.
///
/// invariant: case names are unique, so no two cases share a golden directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    cases: Vec<Case>,
}

/// Parse manifest JSON, rejecting unknown keys, unsafe names and paths, and repeated case names.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let raw: RawManifest = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let mut seen = BTreeSet::new();
    match raw.cases.iter().find(|case| !seen.insert(&case.name)) {
        Some(repeated) => Err(format!(
            "case name {:?} is used twice",
            repeated.name.as_str()
        )),
        None => Ok(Manifest { cases: raw.cases }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minimal_case_scans_the_whole_corpus_without_extra_flags() {
        let manifest = parse(r#"{"cases":[{"name":"a","corpus":"src","report":"json"}]}"#).unwrap();
        let case = &manifest.cases[0];
        assert_eq!(case.paths, vec![RelativePath::current_dir()]);
        assert!(case.args.is_empty());
        assert_eq!(case.report, ReportFormat::Json);
    }

    #[test]
    fn a_case_name_that_is_not_a_plain_directory_name_is_rejected() {
        for unusable in ["", "a/b", "..", "Upper", "a b"] {
            assert!(
                CaseName::try_from(unusable.to_owned()).is_err(),
                "{unusable:?}"
            );
        }
    }

    #[test]
    fn repeated_case_names_are_rejected() {
        let text = r#"{"cases":[
            {"name":"a","corpus":"x","report":"json"},
            {"name":"a","corpus":"y","report":"md"}]}"#;
        assert!(parse(text).unwrap_err().contains("used twice"));
    }

    #[test]
    fn unknown_keys_and_formats_are_rejected() {
        assert!(
            parse(r#"{"cases":[{"name":"a","corpus":"x","report":"json","extra":1}]}"#).is_err()
        );
        assert!(parse(r#"{"cases":[{"name":"a","corpus":"x","report":"xml"}]}"#).is_err());
    }
}
