//! # Project
//!
//! Which project a file belongs to, and so which configuration and `.esaignore` govern it.
//!
//! A run starts in a working directory, whose configuration is found by walking up from it. A
//! directory below it that holds its own `.esaconfig.json` is a nested project: its files are
//! analyzed with that file, as a run started in that directory analyzes them. The editor resolves
//! an open document the same way, with its workspace folder in the working directory's place.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use esa_core::options::Options;

use crate::args::Request;
use crate::scan::ScanRoot;
use crate::{config, ignore, paths};

/// One project: the directory its files are named from, and what governs them.
pub struct Project {
    root: PathBuf,
    pub options: Options,
    /// The patterns of the project's own `.esaignore`. Empty for the working directory's project,
    /// whose patterns have already pruned the scan.
    ignore_patterns: Vec<String>,
}

impl Project {
    /// The name the analysis knows a file by: its path from the project's root.
    ///
    /// decision: not its path from the working directory. Rules that read the path, such as the
    /// test-file check, then give the same answer as a run started in the project.
    pub fn name_of(&self, file: &Path) -> String {
        paths::relative(&self.root, file)
    }

    /// Whether the project's own `.esaignore` excludes a file.
    pub fn ignores(&self, file: &Path) -> bool {
        let root = ScanRoot {
            directory: &self.root,
            ignore_patterns: &self.ignore_patterns,
        };
        root.ignores(file)
    }
}

/// The projects of one run, each read from disk once.
pub struct Projects<'a> {
    directory: &'a Path,
    whole_run: Arc<Project>,
    /// The request whose flags are laid over a nested project's configuration, or `None` when
    /// nested projects are not looked for.
    flags: Option<&'a Request>,
    nested: HashMap<PathBuf, Arc<Project>>,
    /// The project of the files directly in each directory asked about so far.
    by_directory: HashMap<PathBuf, Arc<Project>>,
}

impl<'a> Projects<'a> {
    /// `options` govern the working directory `directory` and every file without a nested
    /// project. Such a file is named from the root of the project the directory is in.
    ///
    /// Pass `None` for `flags` to turn nested projects off (`for_run`).
    pub fn new(directory: &'a Path, options: Options, flags: Option<&'a Request>) -> Self {
        Projects {
            directory,
            whole_run: Arc::new(Project {
                // decision: not the working directory, so that a run started in `tests/`
                // still sees test files. It has no ignore patterns, so the root only names.
                root: config::project_root(directory).to_owned(),
                options,
                ignore_patterns: Vec::new(),
            }),
            flags,
            nested: HashMap::new(),
            by_directory: HashMap::new(),
        }
    }

    /// The project of the file at the absolute path `file`.
    ///
    /// invariant: the nearest directory with a `.esaconfig.json`, from the file's own up to the
    /// working directory, is the project's root. A file outside the working directory, and one
    /// with no such directory, belongs to the working directory's project.
    /// invariant: a nested configuration that cannot be used is an error, as the working
    /// directory's is; the message names the file by its path from the working directory.
    ///
    /// decision: the answer is remembered per directory, because every file in a directory has
    /// the same project. The file system is then asked once per directory and not once per file,
    /// which matters in a deep tree of many small files.
    pub fn of(&mut self, file: &Path) -> Result<Arc<Project>, String> {
        let (Some(flags), Some(directory)) = (self.flags, file.parent()) else {
            return Ok(Arc::clone(&self.whole_run));
        };
        if let Some(known) = self.by_directory.get(directory) {
            return Ok(Arc::clone(known));
        }
        let project = self.in_directory(directory, flags)?;
        self.by_directory
            .insert(directory.to_owned(), Arc::clone(&project));
        Ok(project)
    }

    /// The project of the files directly in `directory`, read from disk when it is a nested
    /// project not met before.
    fn in_directory(&mut self, directory: &Path, flags: &Request) -> Result<Arc<Project>, String> {
        let root = directory
            .ancestors()
            .take_while(|ancestor| ancestor.starts_with(self.directory))
            .find(|ancestor| ancestor.join(config::FILE_NAME).is_file());
        let root = match root {
            Some(root) if root != self.directory => root,
            _ => return Ok(Arc::clone(&self.whole_run)),
        };
        if let Some(known) = self.nested.get(root) {
            return Ok(Arc::clone(known));
        }
        let shown = paths::relative(self.directory, &root.join(config::FILE_NAME));
        let options = config::load(Path::new(&shown), self.directory)?;
        let ignore_file = paths::relative(self.directory, &root.join(ignore::FILE_NAME));
        let ignore_patterns = ignore::load_patterns(root, &ignore_file)?;
        let project = Arc::new(Project {
            root: root.to_owned(),
            options: with_flags(flags, options),
            ignore_patterns,
        });
        self.nested.insert(root.to_owned(), Arc::clone(&project));
        Ok(project)
    }
}

/// A project's options with the request's flags laid over them: built-in defaults, then the
/// configuration file, then command-line flags.
fn with_flags(request: &Request, mut options: Options) -> Options {
    options.rules = request.rules.clone();
    options.nesting = request.nesting.over(options.nesting);
    options.cyclomatic = request.cyclomatic.over(options.cyclomatic);
    options.cognitive = request.cognitive.over(options.cognitive);
    options.parameter_count = request.parameter_count.over(options.parameter_count);
    options.include_test_files(request.include_test_files);
    options
}

/// The projects of the run `request` asks for in the working directory `directory`.
///
/// invariant: the working directory's configuration is `--config` when given, else the nearest
/// `.esaconfig.json` at or above the directory, else the built-in defaults. It is read here, so
/// an unusable one fails the run before any file is scanned.
/// decision: `--config` names one file for the whole run, so nested projects are then not
/// looked for.
pub fn for_run<'a>(request: &'a Request, directory: &'a Path) -> Result<Projects<'a>, String> {
    let config_file: Option<PathBuf> = match &request.config_file {
        // Kept as given, so an error names the path the user typed.
        Some(path) => Some(PathBuf::from(path)),
        None => config::find(directory),
    };
    let options = match config_file {
        Some(path) => config::load(&path, directory)?,
        None => Options::default(),
    };
    let flags = request.config_file.is_none().then_some(request);
    Ok(Projects::new(
        directory,
        with_flags(request, options),
        flags,
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::args::{Invocation, parse};
    use crate::test_support::{Scratch, scratch_directory};

    fn request(arguments: &[&str]) -> Request {
        let arguments: Vec<String> = arguments.iter().map(|word| word.to_string()).collect();
        match parse(&arguments) {
            Ok(Invocation::Run(request)) => *request,
            other => panic!("not a run: {other:?}"),
        }
    }

    /// A working directory with a package `packages/app` that sets its own nesting threshold.
    fn workspace(name: &str) -> Scratch {
        let directory = scratch_directory(name);
        let app = directory.join("packages/app");
        fs::create_dir_all(app.join("src")).unwrap();
        fs::write(
            app.join(config::FILE_NAME),
            r#"{"nesting":{"highThreshold":9}}"#,
        )
        .unwrap();
        directory
    }

    #[test]
    fn a_file_below_a_nested_configuration_gets_that_project() {
        let directory = workspace("project-nested");
        let request = request(&["."]);
        let mut projects = Projects::new(&directory, Options::default(), Some(&request));
        let file = directory.join("packages/app/src/tests/a.py");

        let project = projects.of(&file).unwrap();

        assert_eq!(project.options.nesting.high, 9);
        assert_eq!(
            paths::slash_separated(&project.name_of(&file)),
            "src/tests/a.py"
        );
    }

    #[test]
    fn a_file_without_a_nested_configuration_gets_the_working_directory() {
        let directory = workspace("project-whole-run");
        let request = request(&["."]);
        let mut projects = Projects::new(&directory, Options::default(), Some(&request));
        let default_high = Options::default().nesting.high;

        for file in [
            directory.join("packages/other/a.py"),
            directory.join("a.py"),
            directory.parent().unwrap().join("outside.py"),
        ] {
            let project = projects.of(&file).unwrap();
            assert_eq!(project.options.nesting.high, default_high, "{file:?}");
            let root = config::project_root(&directory);
            assert_eq!(project.name_of(&file), paths::relative(root, &file));
        }
    }

    #[test]
    fn a_run_inside_a_directory_names_files_from_the_project_root() {
        let directory = workspace("project-from-inside");
        fs::create_dir_all(directory.join(".git")).unwrap();
        let tests = directory.join("tests");
        let mut projects = Projects::new(&tests, Options::default(), None);

        let project = projects.of(&tests.join("a.py")).unwrap();

        assert_eq!(
            paths::slash_separated(&project.name_of(&tests.join("a.py"))),
            "tests/a.py"
        );
    }

    #[test]
    fn flags_are_laid_over_a_nested_configuration() {
        let directory = workspace("project-flags");
        let request = request(&[".", "--high-nesting", "4"]);
        let mut projects = Projects::new(&directory, Options::default(), Some(&request));

        let project = projects.of(&directory.join("packages/app/a.py")).unwrap();

        assert_eq!(project.options.nesting.high, 4);
    }

    #[test]
    fn without_flags_nested_projects_are_not_looked_for() {
        let directory = workspace("project-explicit");
        let mut projects = Projects::new(&directory, Options::default(), None);

        let project = projects.of(&directory.join("packages/app/a.py")).unwrap();

        assert_eq!(
            project.options.nesting.high,
            Options::default().nesting.high
        );
    }

    #[test]
    fn a_nested_project_reads_its_own_ignore_file_from_its_root() {
        let directory = workspace("project-ignore");
        let app = directory.join("packages/app");
        fs::write(app.join(ignore::FILE_NAME), "generated/\n").unwrap();
        let request = request(&["."]);
        let mut projects = Projects::new(&directory, Options::default(), Some(&request));

        let project = projects.of(&app.join("generated/api.py")).unwrap();

        assert!(project.ignores(&app.join("generated/api.py")));
        assert!(!project.ignores(&app.join("src/a.py")));
    }

    #[test]
    fn an_unusable_nested_configuration_is_an_error_naming_its_path() {
        let directory = workspace("project-broken");
        fs::write(directory.join("packages/app").join(config::FILE_NAME), "{").unwrap();
        let request = request(&["."]);
        let mut projects = Projects::new(&directory, Options::default(), Some(&request));

        let problem = projects
            .of(&directory.join("packages/app/a.py"))
            .err()
            .unwrap();

        let expected = ["packages", "app", config::FILE_NAME].join(std::path::MAIN_SEPARATOR_STR);
        assert!(
            problem.starts_with(&format!("Invalid configuration {expected}: ")),
            "{problem}"
        );
    }
}
