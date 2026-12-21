//! # Energy State Analyzer for Zed
//!
//! Starts the analyzer's language server (`esa --lsp`, `crates/esa-cli/src/lsp/` in this
//! repository) for the languages `extension.toml` names. Zed shows what the server reports
//! among its other diagnostics. The extension holds no analysis of its own.
//!
//! The server is, in this order: the command the user's settings name, a command on the search
//! path that has `--lsp`, or the native binary of the newest GitHub release that has one for
//! the platform, which the extension downloads.
//!
//! Reading path: `version` (which analyzer can serve, and what a probe of one shows) →
//! `release` (which archive a platform needs and where its binary is) → this file
//! (choosing the command, downloading, and what Zed is told).

mod release;
mod version;

use std::{env, fs};

use release::{Download, INCOMING, Target};
use version::Probe;
use zed_extension_api::http_client::{HttpMethod, HttpRequest, RedirectPolicy};
use zed_extension_api::process;
use zed_extension_api::settings::LspSettings;
use zed_extension_api::{
    self as zed, Command, EnvVars, GithubReleaseOptions, LanguageServerId,
    LanguageServerInstallationStatus, Result, Worktree,
};

/// The repository whose releases hold the native binaries.
const REPOSITORY: &str = "cardamomcode/energy-state-analyzer";

/// How many of the repository's releases are looked through for one with a platform's archive.
const RELEASES_LISTED: u8 = 30;

/// The commands a user may have installed, in the order they are looked for: the npm command,
/// then the native binary under its own name.
const INSTALLED_COMMANDS: [&str; 2] = ["energy-state-analyzer", "esa"];

/// The argument that makes the command line a language server.
const SERVE: &str = "--lsp";

/// The argument a command is probed with. `extension.toml` asks for the capability to run a
/// command with this one argument and no other.
const VERSION: &str = "--version";

/// The directory downloads are kept in: the extension's working directory, which Zed gives it.
const DOWNLOADS: &str = ".";

struct EnergyStateAnalyzer {
    /// The binary a download in this session left, so a second worktree asks GitHub nothing.
    downloaded: Option<String>,
}

/// Whether a file is at `path`.
fn is_file(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|found| found.is_file())
}

/// What running `command --version` in `environment` shows about the command.
fn probe(command: &str, environment: EnvVars) -> Probe {
    let ran = process::Command::new(command)
        .arg(VERSION)
        .envs(environment)
        .output();
    Probe::of(ran.map(|output| (output.status, output.stdout)))
}

/// The absolute path of a file in the downloads. The host starts a probed command from its
/// own working directory, not the extension's, so a relative path would name nothing there.
fn absolute(path: &str) -> Result<String> {
    let directory = env::current_dir()
        .map_err(|problem| format!("the extension has no working directory: {problem}"))?;
    Ok(directory.join(path).to_string_lossy().into_owned())
}

/// The binary of a release downloaded earlier, if one is still there.
fn kept_binary(target: Target) -> Option<String> {
    fs::read_dir(DOWNLOADS)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| release::is_release_directory(name))
        .map(|directory| target.binary_in(&directory))
        .find(|binary| is_file(binary))
}

/// Remove the downloads of every release but the one in `kept`.
///
/// decision: a release that cannot be removed is left; it costs disk space and nothing else,
/// and the next download tries again.
fn remove_other_releases(kept: &str) {
    let Ok(entries) = fs::read_dir(DOWNLOADS) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let other = name
            .to_str()
            .is_some_and(|name| name != kept && release::is_release_directory(name));
        if other {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The newest release among the repository's last `RELEASES_LISTED` that has the platform's
/// archive, when the latest one has not.
///
/// decision: the list is asked of GitHub's API directly, as the extension API gives the latest
/// release or one named by tag and no list. The request names no user and carries no token.
fn listed_download(target: Target, latest: &str) -> Result<Download> {
    let archive = target.archive();
    let missing = |problem: String| format!("release {latest} has no {archive} ({problem})");
    let request = HttpRequest::builder()
        .method(HttpMethod::Get)
        .url(format!(
            "https://api.github.com/repos/{REPOSITORY}/releases?per_page={RELEASES_LISTED}"
        ))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "zed-extension")
        .redirect_policy(RedirectPolicy::FollowAll)
        .build()
        .map_err(missing)?;
    let listing = request.fetch().map_err(|problem| {
        missing(format!(
            "and earlier releases could not be listed: {problem}"
        ))
    })?;
    target
        .newest_in(&String::from_utf8_lossy(&listing.body))
        .ok_or_else(|| missing("and no earlier release has one either".to_owned()))
}

/// The release to download for a platform.
///
/// invariant: it has `--lsp`: a latest release from before the language server is an error
/// that says so, as no earlier one can serve either.
/// invariant: when the latest release lacks the platform's archive, the newest one that has it
/// is the download. A release goes out when one platform's build failed
/// (`.github/workflows/publish.yml`), and its archives are attached one after another.
fn download_for(target: Target) -> Result<Download> {
    let options = GithubReleaseOptions {
        require_assets: true,
        pre_release: false,
    };
    let latest = zed::latest_github_release(REPOSITORY, options)?;
    if let Some(refusal) = version::refusal_of(&latest.version) {
        return Err(refusal);
    }
    let archive = target.archive();
    match latest
        .assets
        .into_iter()
        .find(|asset| asset.name == archive)
    {
        Some(asset) => Ok(Download {
            version: latest.version,
            url: asset.download_url,
        }),
        None => listed_download(target, &latest.version),
    }
}

/// Unpack a download into `INCOMING` and see its binary start.
fn unpack(download: &Download, target: Target) -> Result<()> {
    let archive = target.archive();
    let binary = target.binary_in(INCOMING);
    zed::download_file(&download.url, INCOMING, target.archive_type())
        .map_err(|problem| format!("could not download {archive}: {problem}"))?;
    zed::make_file_executable(&binary)?;
    match probe(&absolute(&binary)?, Vec::new()).start_failure() {
        Some(failure) => Err(failure),
        None => Ok(()),
    }
}

/// Download a release into `directory` and give the path of its binary.
///
/// invariant: `directory` exists only with a whole release in it. The archive is unpacked
/// beside it, its binary is made executable and started once, and only then is it moved into
/// place; whatever a failure or an interrupted session left is removed before the next try.
///
/// decision: the archive is not checked against the `.sha256` file published beside it. The
/// host downloads and unpacks in one step and never shows the extension the archive's bytes,
/// and the checksum comes from the same release over the same connection as the archive, so
/// it would catch a damaged download and not a replaced one. A damaged one fails to unpack or
/// to start, which is caught here.
fn install(download: &Download, directory: &str, target: Target) -> Result<String> {
    let _ = fs::remove_dir_all(INCOMING);
    let _ = fs::remove_dir_all(directory);
    let placed = unpack(download, target).and_then(|()| {
        fs::rename(INCOMING, directory)
            .map_err(|problem| format!("could not keep release {}: {problem}", download.version))
    });
    if placed.is_err() {
        let _ = fs::remove_dir_all(INCOMING);
    }
    placed?;
    remove_other_releases(directory);
    Ok(target.binary_in(directory))
}

impl EnergyStateAnalyzer {
    /// The binary of the release to use, downloaded unless it already is.
    ///
    /// invariant: Zed is told while GitHub is asked and while the archive is downloaded.
    fn latest_binary(&mut self, server: &LanguageServerId, target: Target) -> Result<String> {
        zed::set_language_server_installation_status(
            server,
            &LanguageServerInstallationStatus::CheckingForUpdate,
        );
        let download = download_for(target)?;
        let directory = release::directory_of(&download.version);
        let binary = target.binary_in(&directory);
        if is_file(&binary) {
            return Ok(binary);
        }
        zed::set_language_server_installation_status(
            server,
            &LanguageServerInstallationStatus::Downloading,
        );
        install(&download, &directory, target)
    }

    /// The downloaded binary for this platform.
    ///
    /// invariant: GitHub is asked once per session. After that, and when GitHub cannot be
    /// reached or the download fails, a binary downloaded earlier is used, so the extension
    /// works without a network.
    /// invariant: when there is no binary to use, the reason the download failed is the error.
    /// invariant: the installation status is cleared whenever a binary is given, also the one
    /// kept from an earlier download; a failure is reported by the caller.
    fn downloaded_binary(&mut self, server: &LanguageServerId) -> Result<String> {
        if let Some(binary) = self.downloaded.as_ref().filter(|binary| is_file(binary)) {
            return Ok(binary.clone());
        }
        let (os, architecture) = zed::current_platform();
        let target = Target::of(os, architecture)?;
        let binary = self
            .latest_binary(server, target)
            .or_else(|problem| kept_binary(target).ok_or(problem))?;
        zed::set_language_server_installation_status(
            server,
            &LanguageServerInstallationStatus::None,
        );
        self.downloaded = Some(binary.clone());
        Ok(binary)
    }
}

impl zed::Extension for EnergyStateAnalyzer {
    fn new() -> Self {
        EnergyStateAnalyzer { downloaded: None }
    }

    /// The command Zed starts the server with.
    ///
    /// decision: a command the user installed wins over a download. A project that pins the
    /// analyzer's version then gets the findings of that version in the editor too, and a
    /// machine that may not download still works.
    /// invariant: an installed command known to be from before `--lsp` is passed over, for the
    /// next one or the download: started, it would exit at once and Zed would start it again.
    /// The command the settings name is not probed; the user chose it and its arguments.
    /// invariant: the arguments are `--lsp` unless the user's settings give others; the
    /// environment is the worktree's shell environment, so the npm command finds `node`.
    fn language_server_command(
        &mut self,
        server: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let configured = LspSettings::for_worktree(server.as_ref(), worktree)
            .ok()
            .and_then(|settings| settings.binary);
        let (path, arguments) = match configured {
            Some(binary) => (binary.path, binary.arguments),
            None => (None, None),
        };
        let installed = || {
            INSTALLED_COMMANDS
                .iter()
                .filter_map(|name| worktree.which(name))
                .find(|command| !probe(command, worktree.shell_env()).is_too_old())
        };
        let command = match path.or_else(installed) {
            Some(command) => command,
            None => self.downloaded_binary(server).inspect_err(|problem| {
                let failed = LanguageServerInstallationStatus::Failed(problem.clone());
                zed::set_language_server_installation_status(server, &failed);
            })?,
        };
        Ok(Command {
            command,
            args: arguments.unwrap_or_else(|| vec![SERVE.to_owned()]),
            env: worktree.shell_env(),
        })
    }
}

zed::register_extension!(EnergyStateAnalyzer);
