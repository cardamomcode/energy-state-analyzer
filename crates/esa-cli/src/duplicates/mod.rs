//! # Duplicates
//!
//! Duplicates mode: the files of a run compared with each other for code that is written more
//! than once (`esa_core::duplicates`).

use esa_core::duplicates::{Group, Settings, Source, groups};
use esa_core::report::duplicates::{
    Compared, duplicates_report, render_duplicates_markdown, shown_count,
};
use esa_core::report::render_json;

use self::run::Run;
use self::sources::{FirstPass, Sources, first_pass};
use crate::Failure;
use crate::args::{DiffFormat, DuplicatesRequest};
use crate::project::Projects;
use crate::scan::ScanRoot;

mod run;
mod sources;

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
    let FirstPass { files, fragments } = first_pass(inputs, root, projects, &settings)?;
    let mut run = Run {
        files,
        settings,
        sources: Sources::default(),
    };
    let all = groups(&fragments, &settings, |wanted| {
        run.read(wanted, Source::patterns)
    })?;
    let summary = Compared {
        files: fragments.len(),
        groups: all.len(),
        settings,
    };
    let shown: Vec<Group> = all
        .into_iter()
        .take(shown_count(request.limit, summary.groups))
        .collect();
    let described = run.describe(shown)?;
    Ok(match request.format {
        DiffFormat::Markdown => render_duplicates_markdown(&described, &summary),
        DiffFormat::Json => render_json(&duplicates_report(&described, &summary)),
    })
}
