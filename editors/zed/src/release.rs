//! # Release
//!
//! Which archive of a GitHub release holds the analyzer for a platform, and where the binary
//! is once the archive is unpacked. The names are the ones `crates/esa-cli/pack-binary.sh`
//! gives: the archive `esa-<rust target>.tar.gz` (`.zip` for Windows) holds one directory,
//! `esa-<rust target>`, with the binary `esa` (`esa.exe`) in it.

use zed_extension_api::{Architecture, DownloadedFileType, Os};

/// What every archive, and the directory inside it, starts with.
const ARCHIVE_PREFIX: &str = "esa-";
/// What the directory a release is unpacked into starts with, before the release's version.
const RELEASE_PREFIX: &str = "energy-state-analyzer-";

/// A platform a release has a binary for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// The Rust target the binary was built for, such as `aarch64-apple-darwin`.
    triple: &'static str,
    os: Os,
}

impl Target {
    /// The target for a platform, or why no release has a binary for it.
    ///
    /// invariant: the six targets are the ones `.github/workflows/native-binaries.yml` builds.
    pub fn of(os: Os, architecture: Architecture) -> Result<Self, String> {
        let triple = match (os, architecture) {
            (Os::Linux, Architecture::X8664) => "x86_64-unknown-linux-gnu",
            (Os::Linux, Architecture::Aarch64) => "aarch64-unknown-linux-gnu",
            (Os::Mac, Architecture::X8664) => "x86_64-apple-darwin",
            (Os::Mac, Architecture::Aarch64) => "aarch64-apple-darwin",
            (Os::Windows, Architecture::X8664) => "x86_64-pc-windows-msvc",
            (Os::Windows, Architecture::Aarch64) => "aarch64-pc-windows-msvc",
            (_, Architecture::X86) => {
                return Err(
                    "Energy State Analyzer has no binary for 32-bit x86; install it with npm \
                     and it is found on the search path"
                        .to_owned(),
                );
            }
        };
        Ok(Target { triple, os })
    }

    /// The name of the release asset that holds the binary.
    pub fn archive(self) -> String {
        let suffix = match self.os {
            Os::Windows => "zip",
            Os::Mac | Os::Linux => "tar.gz",
        };
        format!("{ARCHIVE_PREFIX}{}.{suffix}", self.triple)
    }

    /// How the archive is packed.
    pub fn archive_type(self) -> DownloadedFileType {
        match self.os {
            Os::Windows => DownloadedFileType::Zip,
            Os::Mac | Os::Linux => DownloadedFileType::GzipTar,
        }
    }

    /// The path of the binary once the archive is unpacked into `directory`.
    pub fn binary_in(self, directory: &str) -> String {
        let binary = match self.os {
            Os::Windows => "esa.exe",
            Os::Mac | Os::Linux => "esa",
        };
        format!("{directory}/{ARCHIVE_PREFIX}{}/{binary}", self.triple)
    }
}

/// The directory the release of `version` is unpacked into.
pub fn directory_of(version: &str) -> String {
    format!("{RELEASE_PREFIX}{version}")
}

/// Whether a directory name is one `directory_of` gives, for any version.
pub fn is_release_directory(name: &str) -> bool {
    name.starts_with(RELEASE_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_is_named_as_the_release_names_it() {
        let linux = Target::of(Os::Linux, Architecture::X8664).unwrap();
        let windows = Target::of(Os::Windows, Architecture::Aarch64).unwrap();

        assert_eq!(linux.archive(), "esa-x86_64-unknown-linux-gnu.tar.gz");
        assert_eq!(windows.archive(), "esa-aarch64-pc-windows-msvc.zip");
        assert!(matches!(linux.archive_type(), DownloadedFileType::GzipTar));
        assert!(matches!(windows.archive_type(), DownloadedFileType::Zip));
    }

    #[test]
    fn the_binary_is_in_the_directory_the_archive_holds() {
        let mac = Target::of(Os::Mac, Architecture::Aarch64).unwrap();
        let windows = Target::of(Os::Windows, Architecture::X8664).unwrap();
        let directory = directory_of("v2.5.0");

        assert_eq!(
            mac.binary_in(&directory),
            "energy-state-analyzer-v2.5.0/esa-aarch64-apple-darwin/esa"
        );
        assert_eq!(
            windows.binary_in(&directory),
            "energy-state-analyzer-v2.5.0/esa-x86_64-pc-windows-msvc/esa.exe"
        );
        assert!(is_release_directory(&directory));
        assert!(!is_release_directory("esa-v2.5.0"));
    }

    #[test]
    fn every_target_is_one_the_release_workflow_builds_and_none_is_missing() {
        let workflow = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/workflows/native-binaries.yml"
        );
        let built: Vec<String> = std::fs::read_to_string(workflow)
            .unwrap()
            .lines()
            .filter_map(|line| line.trim().strip_prefix("- target: "))
            .map(str::to_owned)
            .collect();
        let platforms = [Os::Linux, Os::Mac, Os::Windows]
            .into_iter()
            .flat_map(|os| [Architecture::X8664, Architecture::Aarch64].map(|cpu| (os, cpu)));

        let mut served: Vec<&str> = platforms
            .map(|(os, cpu)| Target::of(os, cpu).unwrap().triple)
            .collect();

        served.sort_unstable();
        let mut built: Vec<&str> = built.iter().map(String::as_str).collect();
        built.sort_unstable();
        assert_eq!(served, built);
    }

    #[test]
    fn a_platform_without_a_binary_is_refused_by_name() {
        let refused = Target::of(Os::Linux, Architecture::X86).unwrap_err();
        assert!(refused.contains("32-bit x86"), "{refused}");
    }
}
