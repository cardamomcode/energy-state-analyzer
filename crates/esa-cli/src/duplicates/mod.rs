//! # Duplicates
//!
//! Duplicates mode: the files of a run compared with each other for code that is written more
//! than once (`esa_core::duplicates`).

use std::borrow::Cow;

use esa_core::duplicates::{CompareError, Described, Settings, compare};
use esa_core::report::duplicates::{
    Compared, duplicates_report, render_duplicates_markdown, shown_count,
};
use esa_core::report::render_json;
use serde_json::Value;

use self::sources::{FirstPass, first_pass, read};
use crate::Failure;
use crate::args::{DiffFormat, DuplicatesRequest};
use crate::project::Projects;
use crate::scan::ScanRoot;

mod sources;

/// The duplicates of a run, ready to print.
pub struct Listing {
    described: Vec<Described>,
    summary: Compared,
}

impl Listing {
    pub fn markdown(&self) -> String {
        render_duplicates_markdown(&self.described, &self.summary)
    }

    fn json(&self) -> Value {
        duplicates_report(&self.described, &self.summary)
    }

    /// A scan's JSON report with the list as its `duplicates` member.
    pub fn added_to(&self, mut scan: Value) -> Value {
        if let Value::Object(members) = &mut scan {
            members.insert("duplicates".to_owned(), self.json());
        }
        scan
    }

    /// The list in the format a duplicates run asks for, without a trailing newline.
    pub fn render(&self, format: DiffFormat) -> String {
        match format {
            DiffFormat::Markdown => self.markdown(),
            DiffFormat::Json => render_json(&self.json()),
        }
    }
}

/// The duplicates report: the code that occurs in several places of `inputs`.
///
/// decision: the files compared are the files the run names, and nothing decides where a
/// project ends. A run in a subdirectory compares that subdirectory, so the same file can be in
/// a group in one run and in none in a narrower one; the reader chose the question.
/// decision: with no path the report covers the working directory, as a hotspots run does.
/// invariant: a file is left out when its project's `.esaignore` excludes it, and is known to
/// the test-file check by its path from its project's root, as in a scan.
pub fn find(
    request: &DuplicatesRequest,
    include_test_files: bool,
    inputs: &[String],
    root: &ScanRoot,
    projects: &mut Projects,
) -> Result<Listing, Failure> {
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
    let text_of = |name: &str| match files.get(name) {
        Some(file) => read(&file.path, name).map(Cow::Owned),
        None => Err(Failure::Analysis(format!("{name} was not compared"))),
    };
    let shown = |found: usize| shown_count(request.limit, found);
    let found = compare(&fragments, &settings, shown, text_of).map_err(|error| match error {
        CompareError::Read(failure) => failure,
        CompareError::Analysis { file, error } => {
            Failure::Analysis(format!("Could not analyze {file}: {error}"))
        }
    })?;
    Ok(Listing {
        summary: Compared {
            files: fragments.len(),
            groups: found.groups,
            settings,
        },
        described: found.shown,
    })
}
