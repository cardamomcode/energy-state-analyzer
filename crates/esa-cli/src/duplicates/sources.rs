//! # Sources
//!
//! The files of a duplicates run: where each is, how it is read, and the parsed files that are
//! kept between the rounds of a run.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use esa_core::Grammar;
use esa_core::analyze::SourceFile;
use esa_core::duplicates::{FileFragments, Settings, Source, fragments, is_compared};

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

/// How much text the parsed files that are kept may hold together, in bytes.
///
/// tradeoff: a parsed file takes many times the memory of its text, so the files kept are
/// bounded by their text, and a run over more text than this parses some files again.
const KEPT_TEXT: usize = 4 * 1024 * 1024;

/// A parsed file that is kept, with its name in the report and the bytes of its text.
struct Kept {
    name: String,
    text: usize,
    source: Source,
}

/// The parsed files that are kept between the rounds of a run, the one used last at the end.
#[derive(Default)]
pub(super) struct Sources {
    kept: Vec<Kept>,
}

impl Sources {
    /// The parsed file of this name, read now when it is not kept.
    ///
    /// decision: the file that was used longest ago is let go first. The last rounds of a run
    /// ask again and again about the few files that hold copies inside copies.
    /// invariant: the file asked for is kept, whatever its size, so the answer can borrow it.
    pub(super) fn of(
        &mut self,
        name: &str,
        file: &ComparedFile,
        settings: &Settings,
    ) -> Result<&Source, Failure> {
        let kept = match self.kept.iter().position(|kept| kept.name == name) {
            Some(place) => self.kept.remove(place),
            None => {
                let text = read(&file.path, name)?;
                let source = Source::read(SourceFile { name, text: &text }, file.grammar, settings)
                    .map_err(|error| {
                        Failure::Analysis(format!("Could not analyze {name}: {error}"))
                    })?;
                Kept {
                    name: name.to_owned(),
                    text: text.len(),
                    source,
                }
            }
        };
        let mut held: usize = self.kept.iter().map(|kept| kept.text).sum();
        while held + kept.text > KEPT_TEXT && !self.kept.is_empty() {
            held -= self.kept.remove(0).text;
        }
        self.kept.push(kept);
        Ok(&self.kept[self.kept.len() - 1].source)
    }
}
