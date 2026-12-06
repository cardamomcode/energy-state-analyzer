//! Shared helpers for tests that need real files.

use std::path::PathBuf;
use std::{env, fs, process};

/// A fresh, empty directory for one test, under the system temporary directory and unique to this
/// test process, so parallel test runs cannot see each other's files.
pub fn scratch_directory(name: &str) -> PathBuf {
    let directory = env::temp_dir()
        .join(format!("esa-cli-tests-{}", process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}
