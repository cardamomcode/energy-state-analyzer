//! # Uri
//!
//! The file a `file:` address names. A client names every document and workspace folder by such
//! an address; the analyzer knows files by their paths.

use std::path::PathBuf;

/// What an address of a local file starts with.
const FILE_SCHEME: &str = "file://";
/// The one host name that means this machine, besides an empty one.
const LOCAL_HOST: &str = "localhost";
const SLASH: char = '/';
/// What introduces a byte written as two hexadecimal digits.
const ESCAPE: u8 = b'%';
const ESCAPE_DIGITS: usize = 2;
const HEXADECIMAL: u32 = 16;

/// The bytes of `text` with each `%XX` replaced by the byte it stands for; `None` when a `%` is
/// not followed by two hexadecimal digits.
fn unescaped(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        if first != ESCAPE {
            bytes.push(first);
            rest = after;
            continue;
        }
        let digits = std::str::from_utf8(after.get(..ESCAPE_DIGITS)?).ok()?;
        bytes.push(u8::from_str_radix(digits, HEXADECIMAL).ok()?);
        rest = &after[ESCAPE_DIGITS..];
    }
    Some(bytes)
}

/// A path as the platform writes it. On Windows a drive's path arrives as `/c:/work`, and the
/// slash before the drive letter is not part of it.
fn platform_path(path: String) -> PathBuf {
    let drive = path
        .strip_prefix(SLASH)
        .filter(|rest| cfg!(windows) && rest.chars().nth(1) == Some(':'));
    PathBuf::from(drive.map_or(path.clone(), str::to_owned))
}

/// The absolute path of the local file `uri` names.
///
/// invariant: `None` for an address that is not a `file:` address, one that names another
/// machine, and one whose path is not valid UTF-8 or not absolute. A document with such an
/// address — an unsaved buffer, a file inside an archive — has no path to resolve a project
/// from and is not analyzed.
pub fn file_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix(FILE_SCHEME)?;
    let (host, path) = rest.split_at(rest.find(SLASH)?);
    if !(host.is_empty() || host == LOCAL_HOST) {
        return None;
    }
    let path = platform_path(String::from_utf8(unescaped(path)?).ok()?);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_file_address_is_its_path_with_escapes_resolved() {
        assert_eq!(
            file_path("file:///work/my%20repo/bl%C3%A5.py"),
            Some(PathBuf::from("/work/my repo/blå.py"))
        );
        assert_eq!(
            file_path("file://localhost/work/a.py"),
            Some(PathBuf::from("/work/a.py"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_file_address_names_a_drive() {
        assert_eq!(
            file_path("file:///c%3A/work/a.py"),
            Some(PathBuf::from("c:/work/a.py"))
        );
    }

    #[test]
    fn an_address_that_names_no_local_file_has_no_path() {
        for uri in [
            "untitled:Untitled-1",
            "file://server/share/a.py",
            "file:///work/%zz.py",
            "file:///work/%4",
            "file:///work/%FF.py",
            "file://",
        ] {
            assert_eq!(file_path(uri), None, "{uri}");
        }
    }
}
