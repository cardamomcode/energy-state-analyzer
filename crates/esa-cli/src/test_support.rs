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
        // The test process's own directory goes with its last test; while another is running the
        // removal fails and the directory stays.
        if let Some(process_directory) = self.0.parent() {
            let _ = fs::remove_dir(process_directory);
        }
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
