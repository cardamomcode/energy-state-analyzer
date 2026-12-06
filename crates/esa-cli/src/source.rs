//! # Source
//!
//! Reading one file and analyzing it, for both modes.

use std::fs;
use std::path::Path;

use esa_core::Grammar;
use esa_core::analyze::analyze;
use esa_core::options::Options;
use esa_core::violation::Violation;

/// Whether a grammar handles a file of this name.
pub fn is_supported(file_name: &str) -> bool {
    Grammar::for_file_name(file_name).is_some()
}

/// The findings of a file's bytes, analyzed under the given name.
///
/// decision: invalid UTF-8 is replaced, not rejected, as the reference's reader does.
pub fn analyze_named(
    file_name: &str,
    bytes: &[u8],
    options: &Options,
) -> Result<Vec<Violation>, String> {
    let grammar = Grammar::for_file_name(file_name)
        .ok_or_else(|| format!("Unsupported file type: {file_name}"))?;
    let source = String::from_utf8_lossy(bytes);
    analyze(file_name, &source, grammar, options)
        .map_err(|error| format!("Could not analyze {file_name}: {error}"))
}

/// The findings of the file at `path`, analyzed and named in messages as `file_name`.
pub fn read_and_analyze(
    file_name: &str,
    path: &Path,
    options: &Options,
) -> Result<Vec<Violation>, String> {
    let bytes = fs::read(path).map_err(|error| format!("Could not read {file_name}: {error}"))?;
    analyze_named(file_name, &bytes, options)
}
