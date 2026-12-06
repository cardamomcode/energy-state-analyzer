//! # Golden
//!
//! Golden snapshots on disk: one directory per case, one file per document. This is the only module
//! that reads or writes them.

use std::fs;
use std::io;
use std::path::Path;

use crate::snapshot::Snapshot;

/// Read the snapshot stored under `directory`. A directory that does not exist is an empty
/// snapshot, so a case that was never written reports every document as unexpected.
pub fn load(directory: &Path) -> io::Result<Snapshot> {
    let mut snapshot = Snapshot::new();
    if directory.is_dir() {
        collect(directory, "", &mut snapshot)?;
    }
    Ok(snapshot)
}

fn collect(directory: &Path, prefix: &str, snapshot: &mut Snapshot) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), &format!("{name}/"), snapshot)?;
        } else {
            snapshot.insert(name, fs::read_to_string(entry.path())?);
        }
    }
    Ok(())
}

/// Replace whatever is stored under `directory` with `snapshot`.
///
/// decision: the directory is removed first rather than overwritten in place — a document the
/// analyzer no longer produces must not survive as a stale golden file.
/// invariant: document names come from `snapshot::snapshot`, which only yields names that stay
/// inside the directory, so nothing outside it is written.
pub fn store(directory: &Path, snapshot: &Snapshot) -> io::Result<()> {
    if directory.exists() {
        fs::remove_dir_all(directory)?;
    }
    for (name, text) in snapshot {
        let path = directory.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)?;
    }
    Ok(())
}
