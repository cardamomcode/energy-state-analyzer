//! # Ignore
//!
//! The `.esaignore` file a scan reads from the directory it runs in. What the patterns mean is
//! `esa_core::ignore`; this module only finds and reads the file.

use std::fs;
use std::io;
use std::path::Path;

pub use esa_core::ignore::{NamePattern, WILDCARD, is_ignored, parse_patterns};

/// The name of the ignore file read from the directory a scan runs in.
pub const FILE_NAME: &str = ".esaignore";

/// The patterns of the ignore file in `directory`; none when the file does not exist. `shown`
/// is the file's path as a message names it.
///
/// invariant: a file that cannot be read, or that holds a line that can never exclude a file,
/// is an error that names the file.
pub fn load_patterns(directory: &Path, shown: &str) -> Result<Vec<String>, String> {
    match fs::read(directory.join(FILE_NAME)) {
        Ok(bytes) => parse_patterns(&String::from_utf8_lossy(&bytes))
            .map_err(|problems| format!("Invalid {shown}: {}", problems.join("; "))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("Could not read {shown}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_used_is_an_error_naming_it_and_a_missing_one_is_empty() {
        let directory = crate::test_support::scratch_directory("ignore-load");
        assert_eq!(load_patterns(&directory, FILE_NAME), Ok(Vec::new()));
        fs::write(directory.join(FILE_NAME), "gen/\n!a.py\n").unwrap();
        assert_eq!(
            load_patterns(&directory, "app/.esaignore"),
            Err(
                "Invalid app/.esaignore: line 2: a pattern cannot be negated with !: !a.py"
                    .to_owned()
            )
        );
    }
}
