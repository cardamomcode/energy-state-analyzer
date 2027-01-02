//! # Host
//!
//! What the command line asks of the system it runs on besides files: the working directory and
//! `git`. A native build asks the operating system. A WASI build cannot: WASI has neither a
//! working directory nor processes, so the program that runs the module (`npm/cli.js`) supplies
//! both.
//!
//! decision: the WASI build is the whole command line, not a reduced one. Diff mode needs `git`,
//! so the host runs it and hands the result back, and the two builds print the same reports.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::Failure;

/// The program diff mode runs, by the name it is found under on the search path.
pub const GIT: &str = "git";

/// What one `git` command gave.
pub struct GitOutput {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[cfg(not(target_os = "wasi"))]
mod system {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use super::GitOutput;

    use super::GIT;

    pub fn working_directory() -> io::Result<PathBuf> {
        std::env::current_dir()
    }

    pub fn git(arguments: &[&str], directory: &Path) -> io::Result<GitOutput> {
        Command::new(GIT)
            .args(arguments)
            .current_dir(directory)
            .stdin(Stdio::null())
            .output()
            .map(|output| GitOutput {
                success: output.status.success(),
                stdout: output.stdout,
                stderr: output.stderr,
            })
    }
}

#[cfg(target_os = "wasi")]
mod system {
    use std::io;
    use std::path::{Path, PathBuf};

    use super::GitOutput;

    /// The variable in which the host passes its working directory.
    const WORKING_DIRECTORY: &str = "PWD";
    /// What separates the directory and the arguments in a request.
    const SEPARATOR: &str = "\0";
    /// A response starts with whether `git` started, whether it succeeded, and the length of
    /// its standard output as four little-endian bytes; the two outputs follow.
    const HEADER_LENGTH: usize = 6;
    const STARTED: usize = 0;
    const SUCCEEDED: usize = 1;
    const STDOUT_LENGTH: std::ops::Range<usize> = 2..6;

    // The host keeps the response of `run` until `take` copies it into this module's memory.
    #[link(wasm_import_module = "esa_host")]
    unsafe extern "C" {
        /// Run `git`; the request is the directory and the arguments, separated by NUL. Returns
        /// the length of the response.
        #[link_name = "git_run"]
        fn git_run(request: *const u8, length: usize) -> usize;
        /// Copy the response of the last `git_run` to `buffer`.
        #[link_name = "git_take"]
        fn git_take(buffer: *mut u8);
    }

    pub fn working_directory() -> io::Result<PathBuf> {
        std::env::var_os(WORKING_DIRECTORY)
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other("the host did not pass its working directory"))
    }

    pub fn git(arguments: &[&str], directory: &Path) -> io::Result<GitOutput> {
        let request = [&[&*directory.to_string_lossy()], arguments]
            .concat()
            .join(SEPARATOR);
        // SAFETY: `request` outlives the call, and the host reads exactly `request.len()` bytes.
        let length = unsafe { git_run(request.as_ptr(), request.len()) };
        let mut response = vec![0u8; length];
        // SAFETY: `response` holds exactly the `length` bytes the host said it would copy.
        unsafe { git_take(response.as_mut_ptr()) };
        parse(&response).ok_or_else(|| io::Error::other("the host could not start git"))
    }

    /// The parts of a response, or `None` when it is malformed or `git` did not start.
    fn parse(response: &[u8]) -> Option<GitOutput> {
        let header = response.get(..HEADER_LENGTH)?;
        let stdout_length = u32::from_le_bytes(header[STDOUT_LENGTH].try_into().ok()?) as usize;
        let outputs = &response[HEADER_LENGTH..];
        (header[STARTED] == 1 && stdout_length <= outputs.len()).then(|| GitOutput {
            success: header[SUCCEEDED] == 1,
            stdout: outputs[..stdout_length].to_vec(),
            stderr: outputs[stdout_length..].to_vec(),
        })
    }
}

/// The directory relative paths are read from.
pub fn working_directory() -> io::Result<PathBuf> {
    system::working_directory()
}

/// Run `git` with the given arguments in `directory`, with nothing on its standard input.
///
/// invariant: an error means `git` could not be started; a `git` that ran and failed is an
/// output with `success` false.
fn git(arguments: &[&str], directory: &Path) -> io::Result<GitOutput> {
    system::git(arguments, directory)
}

/// What one `git` command gave, or the failure that it could not be started.
///
/// decision: every caller of `git` goes through this or `git_text`, so a `git` that is not on
/// the search path is reported the same way wherever it was needed.
pub fn git_output(arguments: &[&str], directory: &Path) -> Result<GitOutput, Failure> {
    git(arguments, directory)
        .map_err(|error| Failure::Analysis(format!("could not run {GIT}: {error}")))
}

/// The standard output of one `git` command, or the failure that names the command and what
/// `git` said about it.
pub fn git_text(arguments: &[impl AsRef<str>], directory: &Path) -> Result<Vec<u8>, Failure> {
    let arguments: Vec<&str> = arguments.iter().map(AsRef::as_ref).collect();
    let output = git_output(&arguments, directory)?;
    if output.success {
        return Ok(output.stdout);
    }
    // Passing on what git said is best effort; the failure below is reported either way.
    let _ = io::stderr().write_all(&output.stderr);
    Err(Failure::Analysis(format!(
        "Error: Command failed: {GIT} {}\n{}",
        arguments.join(" "),
        String::from_utf8_lossy(&output.stderr)
    )))
}
