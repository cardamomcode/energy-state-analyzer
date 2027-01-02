//! # Hotspots flags
//!
//! What `--hotspots` and the flags that shape its window ask for.

use std::num::NonZeroUsize;

use esa_core::report::file_limit::FileLimit;
use letbang::{Validation, validation};

use super::{DiffFormat, Flags, HotspotsRequest, Report, count_flag};

/// The window a hotspots run reads when the reader names none.
const DEFAULT_SINCE: &str = "6.months";
const DEFAULT_MIN_COMMITS: usize = 2;
const DEFAULT_MAX_FILES_PER_COMMIT: usize = 50;
/// How many hotspots a report lists when the reader names no limit.
pub(super) const DEFAULT_HOTSPOTS: NonZeroUsize = NonZeroUsize::new(20).unwrap();
/// The flags that only a hotspots run reads.
const HOTSPOTS_FLAGS: [&str; 3] = ["since", "min-commits", "max-files-per-commit"];

/// The request `--hotspots` makes, or `None` when the flag is absent.
///
/// decision: a hotspots run is a mode of its own, like a comparison, and not a report format:
/// it reads the history besides the files. The flags that shape the window are refused without
/// `--hotspots`, where they would be ignored without a word.
/// decision: it cannot be combined with `--base-ref` (two ways to say what to compare), and
/// SARIF has no form for a ranking, so asking for it is an error.
pub(super) fn hotspots_request(
    flags: &Flags,
    report: Option<Report>,
    limit: Option<FileLimit>,
) -> Validation<Option<HotspotsRequest>, String> {
    if !flags.contains_key("hotspots") {
        return match HOTSPOTS_FLAGS
            .iter()
            .find(|name| flags.contains_key(**name))
        {
            Some(name) => Err(vec![format!("--{name} applies to --hotspots")]),
            None => Ok(None),
        };
    }
    if flags.contains_key("base-ref") {
        return Err(vec![
            "--hotspots and --base-ref cannot be combined".to_owned(),
        ]);
    }
    if report == Some(Report::Sarif) {
        return Err(vec![
            "--report sarif applies to scan mode; with --hotspots use --report json or md"
                .to_owned(),
        ]);
    }
    validation! {
        let! since = since(flags);
        and! min_commits = count_flag(flags, "min-commits", DEFAULT_MIN_COMMITS);
        and! max_files_per_commit = count_flag(
            flags,
            "max-files-per-commit",
            DEFAULT_MAX_FILES_PER_COMMIT,
        );
        return Some(HotspotsRequest {
            since,
            min_commits,
            max_files_per_commit,
            limit: limit.unwrap_or(FileLimit::Worst(DEFAULT_HOTSPOTS)),
            format: DiffFormat::of(report),
        });
    }
}

/// The start of the window `--since` names, or its default when the flag is absent.
fn since(flags: &Flags) -> Result<String, String> {
    let since = flags
        .get("since")
        .map_or(DEFAULT_SINCE, String::as_str)
        .trim();
    if since.is_empty() {
        return Err("--since must name a point in history, such as 6.months".to_owned());
    }
    Ok(since.to_owned())
}
