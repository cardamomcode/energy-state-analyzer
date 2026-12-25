//! # Sources
//!
//! The files of a duplicates run: where each is, how it is read, and the pieces the first pass
//! finds in each.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use esa_core::Grammar;
use esa_core::analyze::SourceFile;
use esa_core::duplicates::{FileFragments, Settings, fragments, is_compared};

use crate::project::Projects;
use crate::scan::{self, ScanRoot};
use crate::source::FileNames;
use crate::{Failure, paths};

/// A file of the run: where it is, and what parses it.
pub(super) struct ComparedFile {
    pub(super) path: PathBuf,
    pub(super) grammar: Grammar,
}

/// The text of a file, with invalid UTF-8 replaced as a scan replaces it.
pub(super) fn read(path: &PathBuf, name: &str) -> Result<String, Failure> {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| Failure::Analysis(format!("Could not read {name}: {error}")))
}

/// What the first pass over a run's files found.
pub(super) struct FirstPass {
    /// The files that were compared, by the name the report gives them.
    pub(super) files: BTreeMap<String, ComparedFile>,
    /// The fragments of each of those files.
    pub(super) fragments: Vec<FileFragments>,
}

/// Read every file the inputs name whose code is compared.
///
/// invariant: a file is left out when its project's `.esaignore` excludes it, and is known to
/// the test-file check by its path from its project's root, as in a scan.
/// invariant: every file's project is read, so an unusable nested configuration fails the run.
pub(super) fn first_pass(
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
    settings: &Settings,
) -> Result<FirstPass, Failure> {
    let mut found = FirstPass {
        files: BTreeMap::new(),
        fragments: Vec::new(),
    };
    for path in scan::supported_files(inputs, root).map_err(Failure::Analysis)? {
        let project = projects.of(&path).map_err(Failure::Usage)?;
        let given = paths::relative(root.directory, &path);
        let file = match Grammar::for_file_name(&given) {
            Some(grammar) if !project.ignores(&path) => ComparedFile { path, grammar },
            _ => continue,
        };
        let names = FileNames {
            given: &given,
            reported: &project.name_of(&file.path),
        };
        if let Some(fragments) = fragments_of(&file, names, settings)? {
            found.files.insert(fragments.file.clone(), file);
            found.fragments.push(fragments);
        }
    }
    Ok(found)
}

/// The fragments of one file under the name the report gives it, or `None` for a file whose
/// code is not compared, which is not read.
fn fragments_of(
    file: &ComparedFile,
    names: FileNames,
    settings: &Settings,
) -> Result<Option<FileFragments>, Failure> {
    if !is_compared(names.reported, settings) {
        return Ok(None);
    }
    let text = read(&file.path, names.given)?;
    let source = SourceFile {
        name: names.reported,
        text: &text,
    };
    let fragments = fragments(source, file.grammar, settings).map_err(|error| {
        Failure::Analysis(format!("Could not analyze {}: {error}", names.given))
    })?;
    Ok(Some(FileFragments {
        file: paths::slash_separated(names.given),
        grammar: file.grammar,
        fragments,
    }))
}
