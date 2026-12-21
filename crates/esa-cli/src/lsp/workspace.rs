//! # Workspace
//!
//! The findings of one open document: which project governs it, whether an `.esaignore` leaves
//! it out, and its analysis from the text the client holds, not the text on disk.

use std::path::{Path, PathBuf};

use esa_core::violation::Violation;

use crate::args::Request;
use crate::scan::{self, ScanRoot};
use crate::source::{self, FileNames};
use crate::{ignore, paths, project};

/// The folders a client has open, and the request every document is analyzed with.
pub struct Workspace {
    folders: Vec<PathBuf>,
    request: Request,
}

impl Workspace {
    /// A workspace of the given folders, each an absolute path.
    pub fn of(folders: Vec<PathBuf>) -> Self {
        Workspace {
            folders,
            request: Request::without_flags(),
        }
    }

    /// Take up the folders a client has added and drop the ones it has removed.
    ///
    /// invariant: a folder is held once, however often the client adds it.
    pub fn change_folders(&mut self, added: Vec<PathBuf>, removed: &[PathBuf]) {
        self.folders.retain(|folder| !removed.contains(folder));
        for folder in added {
            if !self.folders.contains(&folder) {
                self.folders.push(folder);
            }
        }
    }

    /// The directory a document is analyzed from, as a scan is run from its working directory:
    /// the workspace folder the file is in, or the file's own directory when it is in none.
    ///
    /// invariant: of two folders that hold the file, one inside the other, the inner one is
    /// chosen.
    fn directory_of<'a>(&'a self, file: &'a Path) -> &'a Path {
        self.folders
            .iter()
            .filter(|folder| file.starts_with(folder))
            .max_by_key(|folder| folder.components().count())
            .map(PathBuf::as_path)
            .or_else(|| file.parent())
            .unwrap_or(file)
    }

    /// The findings of the document at the absolute path `file` whose text is `text`.
    ///
    /// invariant: the findings are the ones a scan started in the document's workspace folder
    /// reports for the file, were `text` its content: the same configuration, nested projects,
    /// `.esaignore` files, and name for the rules that read a path.
    /// invariant: a file no grammar handles, one in a dependency, build, or cache directory
    /// below the folder (`scan::is_pruned`), and one an `.esaignore` excludes, has no findings.
    /// A pruned file's own project is not resolved, as a scan never reaches a configuration
    /// inside such a directory.
    /// An unusable configuration or `.esaignore` is an error, as it is for a scan.
    ///
    /// decision: configuration and `.esaignore` are read from disk for every analysis and not
    /// kept. They are a few small files, and a change to one then holds from the next analysis
    /// on, whether or not the client reports changed files.
    pub fn findings(&self, file: &Path, text: &str) -> Result<Vec<Violation>, String> {
        let given = file.to_string_lossy();
        if !source::is_supported(&given) {
            return Ok(Vec::new());
        }
        let directory = self.directory_of(file);
        let mut projects = project::for_run(&self.request, directory)?;
        let ignore_patterns = ignore::load_patterns(directory, ignore::FILE_NAME)?;
        let root = ScanRoot {
            directory,
            ignore_patterns: &ignore_patterns,
        };
        let from_directory = paths::slash_separated(&paths::relative(directory, file));
        if scan::is_pruned(&from_directory) || root.ignores(file) {
            return Ok(Vec::new());
        }
        let project = projects.of(file)?;
        if project.ignores(file) {
            return Ok(Vec::new());
        }
        let names = FileNames {
            given: &given,
            reported: &project.name_of(file),
        };
        source::analyze_named(names, text.as_bytes(), &project.options)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use esa_core::violation::Rule;

    use super::*;
    use crate::config;
    use crate::test_support::{Scratch, scratch_directory};

    /// A line with one magic number, in a file that is not a test file.
    const MAGIC: &str = "def f(x):\n    return x * 42\n";

    /// A folder with a package `packages/app` whose configuration allows the number in `MAGIC`.
    fn folder(name: &str) -> Scratch {
        let directory = scratch_directory(name);
        let app = directory.join("packages/app");
        fs::create_dir_all(&app).unwrap();
        fs::write(
            app.join(config::FILE_NAME),
            r#"{"magicNumber":{"allowlist":[42]}}"#,
        )
        .unwrap();
        directory
    }

    fn rules(workspace: &Workspace, file: &Path) -> Vec<Rule> {
        let findings = workspace.findings(file, MAGIC).unwrap();
        findings.iter().map(|finding| finding.rule).collect()
    }

    #[test]
    fn the_text_given_is_analyzed_and_not_the_file_on_disk() {
        let directory = folder("lsp-text");
        let workspace = Workspace::of(vec![directory.to_path_buf()]);

        assert_eq!(rules(&workspace, &directory.join("a.py")), [Rule::Magic]);
    }

    #[test]
    fn a_nested_configuration_governs_the_documents_below_it() {
        let directory = folder("lsp-nested");
        let workspace = Workspace::of(vec![directory.to_path_buf()]);

        assert_eq!(rules(&workspace, &directory.join("packages/app/a.py")), []);
    }

    #[test]
    fn an_ignored_document_and_an_unsupported_one_have_no_findings() {
        let directory = folder("lsp-ignored");
        fs::write(directory.join(ignore::FILE_NAME), "generated/\n").unwrap();
        let workspace = Workspace::of(vec![directory.to_path_buf()]);

        assert_eq!(rules(&workspace, &directory.join("generated/a.py")), []);
        assert_eq!(rules(&workspace, &directory.join("notes.txt")), []);
    }

    #[test]
    fn a_document_in_a_directory_a_scan_prunes_has_no_findings() {
        let directory = folder("lsp-pruned");
        let dependency = directory.join("node_modules/lib");
        fs::create_dir_all(&dependency).unwrap();
        fs::write(dependency.join(config::FILE_NAME), "{").unwrap();
        let workspace = Workspace::of(vec![directory.to_path_buf()]);

        assert_eq!(rules(&workspace, &dependency.join("a.py")), []);
        assert_eq!(rules(&workspace, &directory.join(".venv/lib/a.py")), []);
    }

    #[test]
    fn folders_are_added_once_and_removed() {
        let directory = folder("lsp-folders");
        let inner = directory.join("packages");
        let file = inner.join("app/a.py");
        let mut workspace = Workspace::of(vec![directory.to_path_buf()]);

        workspace.change_folders(vec![inner.clone(), inner.clone()], &[]);
        assert_eq!(workspace.directory_of(&file), inner);
        assert_eq!(workspace.folders.len(), 2);

        workspace.change_folders(Vec::new(), std::slice::from_ref(&inner));
        assert_eq!(workspace.directory_of(&file), &*directory);
    }

    #[test]
    fn a_document_outside_every_folder_is_analyzed_from_its_own_directory() {
        let directory = folder("lsp-outside");
        let workspace = Workspace::of(vec![directory.join("elsewhere")]);

        assert_eq!(rules(&workspace, &directory.join("a.py")), [Rule::Magic]);
        assert_eq!(rules(&workspace, &directory.join("packages/app/a.py")), []);
    }

    #[test]
    fn the_inner_of_two_folders_that_hold_a_document_is_its_directory() {
        let directory = folder("lsp-inner");
        let inner = directory.join("packages");
        let workspace = Workspace::of(vec![directory.to_path_buf(), inner.clone()]);

        assert_eq!(workspace.directory_of(&inner.join("app/a.py")), inner);
    }

    #[test]
    fn an_unusable_configuration_is_an_error() {
        let directory = folder("lsp-broken");
        fs::write(directory.join(config::FILE_NAME), "{").unwrap();
        let workspace = Workspace::of(vec![directory.to_path_buf()]);

        let problem = workspace.findings(&directory.join("a.py"), MAGIC);

        assert!(problem.unwrap_err().starts_with("Invalid configuration "));
    }
}
