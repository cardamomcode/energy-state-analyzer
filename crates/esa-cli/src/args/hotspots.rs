//! # Hotspots flags
//!
//! What `--hotspots` and the flags that shape its window ask for.

use std::num::NonZeroUsize;

use esa_core::report::file_limit::FileLimit;
use letbang::{Validation, validation};

use super::{DiffFormat, Flags, HotspotsRequest, Report, count_flag, refuse_given};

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
/// decision: it cannot be combined with `--base-ref`: those are two ways to say what to compare.
pub(super) fn hotspots_request(
    flags: &Flags,
    report: Option<Report>,
    limit: Option<FileLimit>,
) -> Validation<Option<HotspotsRequest>, String> {
    if !flags.contains_key("hotspots") {
        return refuse_given(flags, &HOTSPOTS_FLAGS, |name| {
            format!("--{name} applies to --hotspots")
        })
        .map(|()| None);
    }
    validation! {
        let! _ = refuse_given(flags, &["base-ref"], |other| {
            format!("--hotspots and --{other} cannot be combined")
        });
        and! since = since(flags);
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
