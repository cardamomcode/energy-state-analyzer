//! # Release
//!
//! Which archive of a GitHub release holds the analyzer for a platform, and where the binary
//! is once the archive is unpacked. The names are the ones `crates/esa-cli/pack-binary.sh`
//! gives: the archive `esa-<rust target>.tar.gz` (`.zip` for Windows) holds one directory,
//! `esa-<rust target>`, with the binary `esa` (`esa.exe`) in it.
//!
//! Also here: which release in GitHub's list of them to download for a platform. Nothing in
//! this file asks the host for anything, so all of it is tested natively.

use zed_extension_api::serde_json::Value;
use zed_extension_api::{Architecture, DownloadedFileType, Os};

use crate::version;

/// What every archive, and the directory inside it, starts with.
const ARCHIVE_PREFIX: &str = "esa-";
/// What the directory a release is unpacked into starts with, before the release's version.
const RELEASE_PREFIX: &str = "energy-state-analyzer-";

/// The directory an archive is unpacked into until its binary has been seen to start.
///
/// invariant: `is_release_directory` does not hold for it, so what a failed download left in
/// it is never taken for an installed release.
pub const INCOMING: &str = "incoming";

/// A release to download: its version, and the address of its archive for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub version: String,
    pub url: String,
}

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

    /// The newest release that has this platform's archive and can serve, in GitHub's list of
    /// a repository's releases (`GET /repos/…/releases`, newest first).
    ///
    /// invariant: a draft, a pre-release, and a release without `--lsp` are passed over.
    /// A list that is not the JSON GitHub documents holds no release.
    pub fn newest_in(self, listing: &str) -> Option<Download> {
        let archive = self.archive();
        let listing: Value = zed_extension_api::serde_json::from_str(listing).ok()?;
        let flagged = |release: &Value, flag: &str| release[flag].as_bool().unwrap_or(true);
        listing.as_array()?.iter().find_map(|release| {
            let version = release["tag_name"].as_str()?;
            let assets = release["assets"].as_array()?;
            let url = assets
                .iter()
                .find(|asset| asset["name"] == archive.as_str())
                .and_then(|asset| asset["browser_download_url"].as_str())?;
            let usable = !flagged(release, "draft")
                && !flagged(release, "prerelease")
                && version::refusal_of(version).is_none();
            usable.then(|| Download {
                version: version.to_owned(),
                url: url.to_owned(),
            })
        })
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

    /// How far a release in a listing has come.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Draft,
        PreRelease,
        Published,
    }

    #[test]
    fn the_newest_usable_release_with_the_archive_is_the_one_to_download() {
        let windows = Target::of(Os::Windows, Architecture::Aarch64).unwrap();
        let linux = Target::of(Os::Linux, Architecture::Aarch64).unwrap();
        let archive = windows.archive();
        let release = |state: State, tag: &str, assets: &[&str]| {
            let assets: Vec<String> = assets
                .iter()
                .map(|name| {
                    format!(r#"{{"name":"{name}","browser_download_url":"https://x/{name}"}}"#)
                })
                .collect();
            let assets = assets.join(",");
            let (draft, prerelease) = (state == State::Draft, state == State::PreRelease);
            format!(
                r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{prerelease},"assets":[{assets}]}}"#
            )
        };
        let releases = [
            release(State::Draft, "v2.8.0", &[&archive]),
            release(State::PreRelease, "v2.7.0-rc.1", &[&archive]),
            release(
                State::Published,
                "v2.6.0",
                &["esa-x86_64-pc-windows-msvc.zip"],
            ),
            release(State::Published, "v2.5.0", &["other.zip", &archive]),
            release(State::Published, "v2.4.0", &[&archive]),
        ];
        let listing = format!("[{}]", releases.join(","));

        assert_eq!(
            windows.newest_in(&listing),
            Some(Download {
                version: "v2.5.0".to_owned(),
                url: format!("https://x/{archive}"),
            })
        );
        assert_eq!(linux.newest_in(&listing), None);
        assert_eq!(windows.newest_in(r#"{"message":"rate limit"}"#), None);
        assert_eq!(windows.newest_in("not json"), None);
    }

    #[test]
    fn the_incoming_directory_is_no_release_directory() {
        assert!(!is_release_directory(INCOMING));
    }

    #[test]
    fn a_platform_without_a_binary_is_refused_by_name() {
        let refused = Target::of(Os::Linux, Architecture::X86).unwrap_err();
        assert!(refused.contains("32-bit x86"), "{refused}");
    }
}
