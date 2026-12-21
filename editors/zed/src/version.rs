//! # Version
//!
//! Which versions of the analyzer can serve an editor, and what running a command with
//! `--version` shows about it. Nothing in this file asks the host for anything, so all of it
//! is tested natively.

/// The first version of the analyzer whose command line has `--lsp`.
const FIRST_SERVING: Version = Version(2, 5, 0);
/// What a host's refusal to run a command starts with, whether the manifest or the user's
/// settings withhold the capability (Zed's `capability_granter.rs`).
const EXEC_WITHHELD: &str = "capability for process:exec";

/// A version of the analyzer: major, minor, patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// The version a release tag (`v2.5.0`) or the output of `--version` (`2.5.0` and a line
    /// end) names. `None` for text that is not three numbers; a suffix after the patch number,
    /// as in `2.6.0-rc.1`, is not read.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (major, rest) = text.strip_prefix('v').unwrap_or(text).split_once('.')?;
        let (minor, patch) = rest.split_once('.')?;
        let digits = patch.find(|letter: char| !letter.is_ascii_digit());
        let patch = &patch[..digits.unwrap_or(patch.len())];
        Some(Version(
            major.parse().ok()?,
            minor.parse().ok()?,
            patch.parse().ok()?,
        ))
    }

    /// Whether this version's command line can be started as a language server.
    pub fn serves(self) -> bool {
        self >= FIRST_SERVING
    }
}

/// Why a release whose version is `version` cannot be the server, if it cannot.
pub fn refusal_of(version: &str) -> Option<String> {
    let serves = Version::parse(version).is_some_and(Version::serves);
    (!serves).then(|| {
        format!(
            "release {version} of Energy State Analyzer has no language server; the first \
             that has one is 2.5.0"
        )
    })
}

/// What running a command with `--version` showed about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// It ran and printed this.
    Ran(String),
    /// It could not be started, or it failed; the text says how.
    Failed(String),
    /// The host would not run anything, so nothing is known about the command.
    Withheld,
}

impl Probe {
    /// The probe a host's answer amounts to: the exit status and standard output of the
    /// command, or the host's reason for not having them.
    pub fn of(outcome: Result<(Option<i32>, Vec<u8>), String>) -> Self {
        match outcome {
            Ok((Some(0), printed)) => Probe::Ran(String::from_utf8_lossy(&printed).into_owned()),
            Ok((Some(status), _)) => Probe::Failed(format!("it exited with status {status}")),
            Ok((None, _)) => Probe::Failed("it was stopped by a signal".to_owned()),
            Err(problem) if problem.contains(EXEC_WITHHELD) => Probe::Withheld,
            Err(problem) => Probe::Failed(problem),
        }
    }

    /// Whether a command the user installed is left for another, because it is known to be a
    /// version without `--lsp`.
    ///
    /// decision: a command whose version cannot be told is used. Refusing it would turn a
    /// host that runs no probes, or an output this file does not read, into no server at all.
    pub fn is_too_old(&self) -> bool {
        match self {
            Probe::Ran(printed) => Version::parse(printed).is_some_and(|found| !found.serves()),
            Probe::Failed(_) | Probe::Withheld => false,
        }
    }

    /// Why a downloaded binary cannot be the server, if the probe shows it cannot start.
    ///
    /// invariant: the reason names the npm install, which runs where the native binary does
    /// not: on Linux without glibc (Alpine, NixOS) the binary's loader is missing, and
    /// starting it fails with a bare "No such file or directory".
    /// tradeoff: when the host runs no probes, the binary is used unseen.
    pub fn start_failure(&self) -> Option<String> {
        match self {
            Probe::Ran(_) | Probe::Withheld => None,
            Probe::Failed(problem) => Some(format!(
                "the downloaded Energy State Analyzer cannot be started here ({problem}). The \
                 binaries need glibc on Linux; install the analyzer with npm instead \
                 (`npm install --global energy-state-analyzer`) and it is found on the search \
                 path"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_read_from_a_tag_and_from_the_command_line() {
        assert_eq!(Version::parse("v2.5.0"), Some(Version(2, 5, 0)));
        assert_eq!(Version::parse("2.10.3\n"), Some(Version(2, 10, 3)));
        assert_eq!(Version::parse("3.0.0-rc.1"), Some(Version(3, 0, 0)));
        assert_eq!(Version::parse("2.5"), None);
        assert_eq!(Version::parse("esa 2.5.0"), None);
        assert_eq!(Version::parse(""), None);
    }

    #[test]
    fn a_release_before_the_language_server_is_refused_by_version() {
        assert!(refusal_of("v2.4.0").unwrap().contains("v2.4.0"));
        assert!(refusal_of("nightly").is_some());
        assert_eq!(refusal_of("v2.5.0"), None);
        assert_eq!(refusal_of("v2.10.0"), None);
        assert_eq!(refusal_of("v3.0.0"), None);
    }

    #[test]
    fn an_installed_command_is_passed_over_only_when_it_is_known_to_be_too_old() {
        let ran = |printed: &str| Probe::of(Ok((Some(0), printed.as_bytes().to_vec())));

        assert!(ran("2.4.0\n").is_too_old());
        assert!(!ran("2.5.0\n").is_too_old());
        assert!(!ran("something else").is_too_old());
        assert!(!Probe::of(Ok((Some(2), Vec::new()))).is_too_old());
        assert!(!Probe::of(Err("spawn failed".to_owned())).is_too_old());
    }

    #[test]
    fn a_downloaded_binary_that_does_not_start_is_refused_with_the_npm_install() {
        let missing_loader = Probe::of(Err("No such file or directory (os error 2)".to_owned()));
        let truncated = Probe::of(Ok((None, Vec::new())));
        let withheld = Probe::of(Err(
            "capability for process:exec /x/esa [\"--version\"] is not granted by the \
             extension host"
                .to_owned(),
        ));
        let started = Probe::of(Ok((Some(0), b"2.5.0\n".to_vec())));

        let refused = missing_loader.start_failure().unwrap();
        assert!(refused.contains("No such file or directory"), "{refused}");
        assert!(refused.contains("npm install --global"), "{refused}");
        assert!(truncated.start_failure().unwrap().contains("signal"));
        assert_eq!(withheld, Probe::Withheld);
        assert_eq!(withheld.start_failure(), None);
        assert_eq!(started.start_failure(), None);
    }
}
