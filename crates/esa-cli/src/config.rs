//! # Config
//!
//! Finding and reading `.esaconfig.json`, the project file that sets detector thresholds for every
//! host. What the document may hold is defined in `esa_core::config`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use esa_core::config::options_from;
use esa_core::options::Options;
use serde_json::Value;

/// The name of the project configuration file.
pub const FILE_NAME: &str = ".esaconfig.json";

/// The nearest configuration file at or above `directory`, if any.
pub fn find(directory: &Path) -> Option<PathBuf> {
    directory
        .ancestors()
        .map(|ancestor| ancestor.join(FILE_NAME))
        .find(|candidate| candidate.is_file())
}

/// Read a configuration file and lay it over the built-in defaults.
///
/// invariant: a file that is found must be usable — a missing explicit file, unreadable text,
/// malformed JSON, an unknown key, or a wrongly typed value is an error, never a fall-back to
/// defaults, so a misspelled key cannot leave a default in force unnoticed.
/// invariant: a relative `path` is read from `directory`, never from the process's own working
/// directory, which a WASI build does not have. Messages name the path as given.
pub fn load(path: &Path, directory: &Path) -> Result<Options, String> {
    let shown = path.display();
    let text = fs::read_to_string(directory.join(path)).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("Configuration file not found: {shown}"),
        _ => format!("Could not read configuration {shown}: {error}"),
    })?;
    let invalid = |problem: String| format!("Invalid configuration {shown}: {problem}");
    let document: Value =
        serde_json::from_str(&text).map_err(|error| invalid(error.to_string()))?;
    options_from(&document).map_err(|problems| invalid(problems.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::scratch_directory;

    #[test]
    fn a_relative_path_is_read_from_the_given_directory_and_named_as_given() {
        let directory = scratch_directory("config-relative");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("strict.json"), "{ nope").unwrap();

        // Read from `directory`, so the malformed text is found; a file of that name in the
        // process's own working directory would not be.
        assert!(
            load(Path::new("strict.json"), &directory)
                .unwrap_err()
                .starts_with("Invalid configuration strict.json: ")
        );
        assert_eq!(
            load(Path::new("absent.json"), &directory).unwrap_err(),
            "Configuration file not found: absent.json"
        );
    }

    #[test]
    fn a_missing_file_and_malformed_text_are_distinct_errors() {
        let directory = scratch_directory("config-load");
        fs::create_dir_all(&directory).unwrap();
        let broken = directory.join("broken.json");
        fs::write(&broken, "{ nope").unwrap();

        assert!(
            load(&directory.join("absent.json"), &directory)
                .unwrap_err()
                .starts_with("Configuration file not found: ")
        );
        assert!(
            load(&broken, &directory)
                .unwrap_err()
                .starts_with("Invalid configuration ")
        );
    }

    #[test]
    fn the_nearest_file_at_or_above_a_directory_is_found() {
        let directory = scratch_directory("config-find");
        let nested = directory.join("a/b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(directory.join("a").join(FILE_NAME), "{}").unwrap();

        assert_eq!(find(&nested), Some(directory.join("a").join(FILE_NAME)));
    }
}
