//! # Energy State Analyzer for Zed
//!
//! Starts the analyzer's language server (`esa --lsp`, `crates/esa-cli/src/lsp/` in this
//! repository) for the languages `extension.toml` names. Zed shows what the server reports
//! among its other diagnostics. The extension holds no analysis of its own.
//!
//! The server is, in this order: the command the user's settings name, a command on the search
//! path, or the native binary of the latest GitHub release, which the extension downloads.
//!
//! Reading path: `release` (which archive a platform needs and where its binary is) → this file
//! (choosing the command, downloading, and what Zed is told).

mod release;

use std::fs;

use release::Target;
use zed_extension_api::settings::LspSettings;
use zed_extension_api::{
    self as zed, Command, GithubReleaseOptions, LanguageServerId, LanguageServerInstallationStatus,
    Result, Worktree,
};

/// The repository whose releases hold the native binaries.
const REPOSITORY: &str = "cardamomcode/energy-state-analyzer";

/// The commands a user may have installed, in the order they are looked for: the npm command,
/// then the native binary under its own name.
const INSTALLED_COMMANDS: [&str; 2] = ["energy-state-analyzer", "esa"];

/// The argument that makes the command line a language server.
const SERVE: &str = "--lsp";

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

impl EnergyStateAnalyzer {
    /// The binary of the latest release, downloaded unless it already is.
    ///
    /// invariant: Zed is told while GitHub is asked and while the archive is downloaded, and
    /// the status is cleared when the binary is there.
    fn latest_binary(&mut self, server: &LanguageServerId, target: Target) -> Result<String> {
        zed::set_language_server_installation_status(
            server,
            &LanguageServerInstallationStatus::CheckingForUpdate,
        );
        let options = GithubReleaseOptions {
            require_assets: true,
            pre_release: false,
        };
        let latest = zed::latest_github_release(REPOSITORY, options)?;
        let archive = target.archive();
        let asset = latest
            .assets
            .iter()
            .find(|asset| asset.name == archive)
            .ok_or_else(|| format!("release {} has no {archive}", latest.version))?;

        let directory = release::directory_of(&latest.version);
        let binary = target.binary_in(&directory);
        if !is_file(&binary) {
            zed::set_language_server_installation_status(
                server,
                &LanguageServerInstallationStatus::Downloading,
            );
            zed::download_file(&asset.download_url, &directory, target.archive_type())
                .map_err(|problem| format!("could not download {archive}: {problem}"))?;
            zed::make_file_executable(&binary)?;
            remove_other_releases(&directory);
        }
        zed::set_language_server_installation_status(
            server,
            &LanguageServerInstallationStatus::None,
        );
        Ok(binary)
    }

    /// The downloaded binary for this platform.
    ///
    /// invariant: GitHub is asked once per session. After that, and when GitHub cannot be
    /// reached, a binary downloaded earlier is used, so the extension works without a network.
    /// invariant: when there is no binary to use, the reason GitHub gave is the error.
    fn downloaded_binary(&mut self, server: &LanguageServerId) -> Result<String> {
        if let Some(binary) = self.downloaded.as_ref().filter(|binary| is_file(binary)) {
            return Ok(binary.clone());
        }
        let (os, architecture) = zed::current_platform();
        let target = Target::of(os, architecture)?;
        let binary = self
            .latest_binary(server, target)
            .or_else(|problem| kept_binary(target).ok_or(problem))?;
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
                .find_map(|name| worktree.which(name))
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
