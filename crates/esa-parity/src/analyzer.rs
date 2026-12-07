//! # Analyzer
//!
//! The analyzer under test as an external command. Any implementation that accepts the published
//! command line and prints the published reports can be checked: the native `esa` binary by default,
//! or another build named on the command line, such as the WebAssembly one.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::snapshot::Outcome;

/// A program plus the leading arguments that select the analyzer, such as `node dist/cli.js` for the F# build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analyzer {
    pub program: OsString,
    pub leading_arguments: Vec<OsString>,
}

impl Analyzer {
    /// Run the analyzer in `directory` with `arguments` and return what it printed.
    ///
    /// invariant: only exit codes 0 (nothing at or above the failure level) and 1 (findings) are
    /// outcomes. Any other end — a usage error, a crash, a signal — is an error carrying the
    /// analyzer's stderr, because no case in the manifest is expected to end that way.
    pub fn run(&self, directory: &Path, arguments: &[OsString]) -> Result<Outcome, String> {
        let output = Command::new(&self.program)
            .args(&self.leading_arguments)
            .args(arguments)
            .current_dir(directory)
            .output()
            .map_err(|error| format!("cannot start {}: {error}", self.program.to_string_lossy()))?;

        match output.status.code() {
            Some(exit_code @ (0 | 1)) => String::from_utf8(output.stdout)
                .map(|stdout| Outcome { exit_code, stdout })
                .map_err(|_| "the analyzer printed output that is not UTF-8".to_owned()),
            _ => Err(format!(
                "the analyzer ended with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        }
    }
}
