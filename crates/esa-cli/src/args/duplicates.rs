//! # Duplicates flags
//!
//! What `--duplicates`, `--with-duplicates`, and the flags only they read ask for.

use std::num::NonZeroUsize;

use esa_core::duplicates::Settings;
use esa_core::report::file_limit::FileLimit;
use letbang::{Validation, into_validation, validation};

use super::{
    DUPLICATES, DiffFormat, DuplicatesRequest, Flags, Report, WITH_DUPLICATES, count_flag,
};

/// How many groups of duplicates a report lists when the reader names no limit.
pub(super) const DEFAULT_DUPLICATES: NonZeroUsize = NonZeroUsize::new(20).unwrap();
/// The flags that only a run that lists duplicates reads.
const DUPLICATES_FLAGS: [&str; 2] = ["min-tokens", "min-copies"];

/// The request `--duplicates` or `--with-duplicates` makes, or `None` when neither is given.
///
/// decision: a duplicates run is a mode of its own, like a hotspots run: it compares the files
/// of a run with each other, where a scan reads each file alone. Its flags are refused without
/// one of the two flags, where they would be ignored without a word.
/// decision: `--with-duplicates` adds the list to a scan, so that one run in a pipeline gives
/// both. The scan is what it is without the flag: its findings, its scores, and what fails it.
/// decision: neither can be combined with `--base-ref` or `--hotspots`, each of which says what
/// else to do with the files, and SARIF has no form for a group of places, so asking for it is
/// an error.
/// decision: with a scan the list holds the 20 groups that repeat the most. `--top` and
/// `--full` there are about the files of a human report, and one number cannot say both.
pub(super) fn duplicates_request(
    flags: &Flags,
    report: Option<Report>,
    limit: Option<FileLimit>,
) -> Validation<Option<DuplicatesRequest>, String> {
    let Some(flag) = into_validation(duplicates_flag(flags))? else {
        return Ok(None);
    };
    let with_scan = flag == WITH_DUPLICATES;
    let listed = FileLimit::Worst(DEFAULT_DUPLICATES);
    let defaults = Settings::default();
    validation! {
        let! _ = refuse_beside_duplicates(flags, flag, report);

        let! min_tokens = count_flag(flags, "min-tokens", defaults.min_tokens);
        and! min_copies = count_flag(flags, "min-copies", defaults.min_copies);
        return Some(DuplicatesRequest {
            min_tokens,
            min_copies,
            limit: if with_scan {
                listed
            } else {
                limit.unwrap_or(listed)
            },
            format: match report {
                // A scan is printed as JSON unless a format is named, and so is its list.
                None if with_scan => DiffFormat::Json,
                _ => DiffFormat::of(report),
            },
        });
    }
}

/// Which of `--duplicates` and `--with-duplicates` is given, or `None` when neither is, and then
/// no flag that only they read.
fn duplicates_flag(flags: &Flags) -> Result<Option<&'static str>, String> {
    let given = |name: &str| flags.contains_key(name);
    match (given(DUPLICATES), given(WITH_DUPLICATES)) {
        (true, true) => Err(format!(
            "--{DUPLICATES} and --{WITH_DUPLICATES} cannot be combined"
        )),
        (true, false) => Ok(Some(DUPLICATES)),
        (false, true) => Ok(Some(WITH_DUPLICATES)),
        (false, false) => match DUPLICATES_FLAGS.into_iter().find(|name| given(name)) {
            Some(name) => Err(format!(
                "--{name} applies to --{DUPLICATES} and --{WITH_DUPLICATES}"
            )),
            None => Ok(None),
        },
    }
}

/// Refuse what cannot stand beside `flag`, the one of the two duplicates flags that is given.
fn refuse_beside_duplicates(
    flags: &Flags,
    flag: &str,
    report: Option<Report>,
) -> Result<(), String> {
    if let Some(other) = ["base-ref", "hotspots"]
        .into_iter()
        .find(|name| flags.contains_key(*name))
    {
        return Err(format!("--{flag} and --{other} cannot be combined"));
    }
    match report {
        Some(Report::Sarif) if flag == WITH_DUPLICATES => Err(format!(
            "--report sarif has no form for duplicates; with --{flag} use --report json, md, or human"
        )),
        Some(Report::Sarif) => Err(format!(
            "--report sarif applies to scan mode; with --{flag} use --report json or md"
        )),
        _ => Ok(()),
    }
}
