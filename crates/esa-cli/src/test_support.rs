//! Shared helpers for tests that need real files.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

/// A directory that exists for one test and is removed when the test is done with it.
pub struct Scratch(PathBuf);

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fresh, empty directory for one test, under the system temporary directory and unique to this
/// test process, so parallel test runs cannot see each other's files.
pub fn scratch_directory(name: &str) -> Scratch {
    // invariant: tests share no directory that one of them removes. Removing a shared parent makes
    // `create_dir_all` fail in a test that starts at that moment.
    let directory = env::temp_dir().join(format!("esa-cli-tests-{}-{name}", process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    Scratch(directory)
}

mod tests {
    use super::*;

    #[test]
    fn a_scratch_directory_is_directly_in_the_system_temporary_directory() {
        let directory = scratch_directory("scratch-parent");
        assert_eq!(directory.parent(), Some(env::temp_dir().as_path()));
    }
}
