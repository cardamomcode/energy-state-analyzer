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
        // tradeoff: the test process's own directory is left behind, empty. Removing it here
        // raced with a test on another thread that was creating its directory inside it, and that
        // test then failed with "File exists".
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fresh, empty directory for one test, under the system temporary directory and unique to this
/// test process, so parallel test runs cannot see each other's files.
pub fn scratch_directory(name: &str) -> Scratch {
    let directory = env::temp_dir()
        .join(format!("esa-cli-tests-{}", process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    Scratch(directory)
}
