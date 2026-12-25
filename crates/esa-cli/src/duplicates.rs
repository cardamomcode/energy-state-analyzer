//! # Duplicates
//!
//! Duplicates mode: the files of a run compared with each other for code that is written more
//! than once (`esa_core::duplicates`).

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use esa_core::Grammar;
use esa_core::analyze::SourceFile;
use esa_core::duplicates::{
    FileFragments, Group, Settings, differences, fragments, groups, is_compared, names_in,
};
use esa_core::report::duplicates::{
    Compared, Described, duplicates_report, render_duplicates_markdown, shown_count,
};
use esa_core::report::render_json;

use crate::args::{DiffFormat, DuplicatesRequest};
use crate::project::Projects;
use crate::scan::{self, ScanRoot};
use crate::source::FileNames;
use crate::{Failure, paths};

/// A file of the run: where it is, and what parses it.
struct ComparedFile {
    path: PathBuf,
    grammar: Grammar,
}

/// The text of a file, with invalid UTF-8 replaced as a scan replaces it.
fn read(path: &PathBuf, name: &str) -> Result<String, Failure> {
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| Failure::Analysis(format!("Could not read {name}: {error}")))
}

/// The duplicates report: the code that occurs in several places of `inputs`.
///
/// decision: the files compared are the files the run names, and nothing decides where a
/// project ends. A run in a subdirectory compares that subdirectory, so the same file can be in
/// a group in one run and in none in a narrower one; the reader chose the question.
/// decision: with no path the report covers the working directory, as a hotspots run does.
/// invariant: a file is left out when its project's `.esaignore` excludes it, and is known to
/// the test-file check by its path from its project's root, as in a scan.
pub fn report(
    request: &DuplicatesRequest,
    include_test_files: bool,
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
) -> Result<String, Failure> {
    let settings = Settings {
        min_tokens: request.min_tokens,
        min_copies: request.min_copies,
        include_test_files,
    };
    let whole_directory = [".".to_owned()];
    let inputs = if inputs.is_empty() {
        &whole_directory[..]
    } else {
        inputs
    };
    let files = scan::supported_files(inputs, root).map_err(Failure::Analysis)?;
    let mut compared: BTreeMap<String, ComparedFile> = BTreeMap::new();
    let mut found: Vec<FileFragments> = Vec::new();
    for path in files {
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
        if let Some(fragments) = fragments_of(&file, names, &settings)? {
            compared.insert(fragments.file.clone(), file);
            found.push(fragments);
        }
    }

    let all = groups(&found, &settings);
    let summary = Compared {
        files: found.len(),
        groups: all.len(),
        settings,
    };
    let shown: Vec<Group> = all
        .into_iter()
        .take(shown_count(request.limit, summary.groups))
        .collect();
    let described = describe(shown, &compared, &settings)?;
    Ok(match request.format {
        DiffFormat::Markdown => render_duplicates_markdown(&described, &summary),
        DiffFormat::Json => render_json(&duplicates_report(&described, &summary)),
    })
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

/// Each group with what its copies disagree on, which is read from the files a second time.
///
/// tradeoff: the files of the groups shown are parsed twice, so that the first pass keeps a
/// fingerprint for each piece of every file and not its names.
fn describe(
    shown: Vec<Group>,
    compared: &BTreeMap<String, ComparedFile>,
    settings: &Settings,
) -> Result<Vec<Described>, Failure> {
    let mut wanted: BTreeMap<&str, Vec<Range<usize>>> = BTreeMap::new();
    for copy in shown.iter().flat_map(|group| &group.copies) {
        wanted
            .entry(&copy.file)
            .or_default()
            .push(copy.span.clone());
    }
    let mut names: BTreeMap<(&str, usize, usize), Vec<String>> = BTreeMap::new();
    for (name, spans) in &wanted {
        let Some(file) = compared.get(*name) else {
            continue;
        };
        let text = read(&file.path, name)?;
        let source = SourceFile { name, text: &text };
        let lists = names_in(source, file.grammar, settings, spans)
            .map_err(|error| Failure::Analysis(format!("Could not analyze {name}: {error}")))?;
        for piece in lists {
            names.insert((name, piece.span.start, piece.span.end), piece.names);
        }
    }
    let described = shown
        .iter()
        .map(|group| {
            let lists: Vec<Vec<String>> = group
                .copies
                .iter()
                .filter_map(|copy| {
                    names
                        .get(&(copy.file.as_str(), copy.span.start, copy.span.end))
                        .cloned()
                })
                .collect();
            Described {
                group: group.clone(),
                differences: differences(&lists),
            }
        })
        .collect();
    Ok(described)
}
