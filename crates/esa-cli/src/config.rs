//! # Config
//!
//! Finding and reading `.esaconfig.json`, the project file that sets detector thresholds for every
//! host. What the document may hold is defined in `esa_core::config`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use esa_core::config::{EXTENDS_KEY, layered, options_from};
use esa_core::options::Options;
use serde_json::Value;

use crate::paths;

/// The name of the project configuration file.
pub const FILE_NAME: &str = ".esaconfig.json";

/// The nearest configuration file at or above `directory`, if any.
pub fn find(directory: &Path) -> Option<PathBuf> {
    directory
        .ancestors()
        .map(|ancestor| ancestor.join(FILE_NAME))
        .find(|candidate| candidate.is_file())
}

/// What marks the top of a git checkout: a directory, or a file in a worktree or submodule.
const GIT_MARKER: &str = ".git";

/// The root of the project `directory` is in: the nearest directory at or above it that holds a
/// configuration file or is the top of a git checkout, else `directory` itself.
pub fn project_root(directory: &Path) -> &Path {
    directory
        .ancestors()
        .find(|ancestor| ancestor.join(FILE_NAME).is_file() || ancestor.join(GIT_MARKER).exists())
        .unwrap_or(directory)
}

/// The most files one configuration may build on through `extends`, one after the other. It
/// bounds a chain that never ends, such as one that runs through a directory link to itself.
const LONGEST_EXTENDS_CHAIN: usize = 16;

/// Read a configuration file, with the files it extends, and lay it over the built-in defaults.
///
/// invariant: a file that is found must be usable — a missing explicit file, unreadable text,
/// malformed JSON, an unknown key, or a wrongly typed value is an error, never a fall-back to
/// defaults, so a misspelled key cannot leave a default in force unnoticed. The same holds for
/// every file reached through `extends`.
/// invariant: a relative `path` is read from `directory`, never from the process's own working
/// directory, which a WASI build does not have. Messages name the path as given.
pub fn load(path: &Path, directory: &Path) -> Result<Options, String> {
    let document = document(path, directory, &mut Vec::new())?;
    options_from(&document).map_err(|problems| invalid(path, &problems.join("; ")))
}

fn invalid(path: &Path, problem: &str) -> String {
    format!("Invalid configuration {}: {problem}", path.display())
}

/// One file's own document, checked against the schema.
fn own_document(path: &Path, directory: &Path) -> Result<Value, String> {
    let shown = path.display();
    let text = fs::read_to_string(directory.join(path)).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("Configuration file not found: {shown}"),
        _ => format!("Could not read configuration {shown}: {error}"),
    })?;
    let document: Value =
        serde_json::from_str(&text).map_err(|error| invalid(path, &error.to_string()))?;
    options_from(&document).map_err(|problems| invalid(path, &problems.join("; ")))?;
    Ok(document)
}

/// A file's document laid over the documents of the files it extends.
///
/// invariant: `extends` is a path read from the directory of the file that holds it. The file
/// it names may extend another; each file is checked on its own, so a problem names the file
/// it is in, followed by the file that extends it.
/// invariant: a file that extends itself, directly or through others, is an error. `chain`
/// holds the absolute paths of the files being read, outermost first.
fn document(path: &Path, directory: &Path, chain: &mut Vec<PathBuf>) -> Result<Value, String> {
    let absolute = paths::resolve(directory, &path.to_string_lossy());
    if chain.contains(&absolute) {
        return Err(invalid(path, "\"extends\" leads back to this file"));
    }
    if chain.len() == LONGEST_EXTENDS_CHAIN {
        return Err(invalid(
            path,
            &format!("more than {LONGEST_EXTENDS_CHAIN} files extend one another"),
        ));
    }
    let own = own_document(path, directory)?;
    let Some(extended) = own.get(EXTENDS_KEY).and_then(Value::as_str) else {
        return Ok(own);
    };
    let holder = absolute.parent().unwrap_or(directory);
    let base_path = paths::relative(directory, &paths::resolve(holder, extended));
    chain.push(absolute);
    let base = document(Path::new(&base_path), directory, chain)
        .map_err(|problem| format!("{problem} (extended by {})", path.display()))?;
    Ok(layered(&base, &own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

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

    #[test]
    fn a_project_root_is_the_nearest_configuration_file_or_checkout() {
        let directory = scratch_directory("config-root");
        let nested = directory.join("a/b");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(directory.join(GIT_MARKER)).unwrap();

        assert_eq!(project_root(&nested), &*directory);
        fs::write(directory.join("a").join(FILE_NAME), "{}").unwrap();
        assert_eq!(project_root(&nested), directory.join("a"));
    }

    /// The text of a base configuration file and of the one in `packages/app`.
    struct Extending<'a> {
        base: &'a str,
        app: &'a str,
    }

    /// A directory with a base file and `packages/app`, whose file extends it.
    fn extending(name: &str, files: &Extending) -> Scratch {
        let directory = scratch_directory(name);
        fs::create_dir_all(directory.join("packages/app")).unwrap();
        fs::write(directory.join(FILE_NAME), files.base).unwrap();
        fs::write(directory.join("packages/app").join(FILE_NAME), files.app).unwrap();
        directory
    }

    fn app_file() -> PathBuf {
        ["packages", "app", FILE_NAME].iter().collect()
    }

    #[test]
    fn an_extending_file_is_laid_over_the_file_it_names_relative_to_itself() {
        let directory = extending(
            "config-extends",
            &Extending {
                base: r#"{"nesting":{"mediumThreshold":2,"highThreshold":6},"cyclomaticComplexity":{"highThreshold":30}}"#,
                app: r#"{"extends":"../../.esaconfig.json","nesting":{"highThreshold":4}}"#,
            },
        );

        let options = load(&app_file(), &directory).unwrap();

        assert_eq!((options.nesting.medium, options.nesting.high), (2, 4));
        assert_eq!(options.cyclomatic.high, 30);
    }

    #[test]
    fn a_problem_in_an_extended_file_names_it_and_the_file_that_extends_it() {
        let directory = extending(
            "config-extends-broken",
            &Extending {
                base: r#"{"nestng":{}}"#,
                app: r#"{"extends":"../../.esaconfig.json"}"#,
            },
        );

        let problem = load(&app_file(), &directory).unwrap_err();

        assert!(
            problem.starts_with("Invalid configuration .esaconfig.json: unknown key \"nestng\""),
            "{problem}"
        );
        assert!(
            problem.ends_with(&format!("(extended by {})", app_file().display())),
            "{problem}"
        );
    }

    #[test]
    fn a_missing_extended_file_is_an_error_naming_the_file_that_extends_it() {
        let directory = scratch_directory("config-extends-absent");
        fs::write(directory.join("alone.json"), r#"{"extends":"absent.json"}"#).unwrap();

        assert_eq!(
            load(Path::new("alone.json"), &directory).unwrap_err(),
            "Configuration file not found: absent.json (extended by alone.json)"
        );
    }

    #[test]
    fn a_file_that_extends_itself_through_another_is_an_error() {
        let directory = extending(
            "config-extends-cycle",
            &Extending {
                base: r#"{"extends":"packages/app/.esaconfig.json"}"#,
                app: r#"{"extends":"../../.esaconfig.json"}"#,
            },
        );

        let problem = load(Path::new(FILE_NAME), &directory).unwrap_err();

        assert!(
            problem.starts_with(
                "Invalid configuration .esaconfig.json: \"extends\" leads back to this file"
            ),
            "{problem}"
        );
    }
}
