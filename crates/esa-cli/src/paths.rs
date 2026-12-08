//! # Paths
//!
//! Path arithmetic on text alone, with the results Node's `path.resolve` and `path.relative` give
//! on the platform the analyzer runs on, because report paths and ignore matching are defined by
//! them in the reference.
//!
//! decision: a relative path is spelled with the platform's separator, so the path arithmetic and
//! the messages that name a file on disk read as the platform does. A report names a file with
//! `/` on every platform, so a report is the same everywhere; callers that report a path, or
//! match one against slash-separated patterns, convert it with `slash_separated`.

use std::path::{Component, MAIN_SEPARATOR, MAIN_SEPARATOR_STR, Path, PathBuf};

const SLASH: &str = "/";
const SLASH_CHAR: char = '/';

/// `input` made absolute against `base` and normalized: no `.`, and each `..` removes the
/// component before it. The file system is not consulted, so symbolic links are not followed.
pub fn resolve(base: &Path, input: &str) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in base.join(input).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => drop(resolved.pop()),
            other => resolved.push(other),
        }
    }
    resolved
}

/// Whether two components name the same directory. Windows names are compared without regard to
/// letter case, as Node compares them there.
fn same_component(left: &Component, right: &Component) -> bool {
    if cfg!(windows) {
        let lowered = |part: &Component| part.as_os_str().to_string_lossy().to_lowercase();
        lowered(left) == lowered(right)
    } else {
        left == right
    }
}

/// The path that leads from the directory `from` to `to`, spelled with the platform's separator;
/// empty when they are equal.
///
/// invariant: both arguments are absolute and normalized, as `resolve` returns them.
/// invariant: when the two share nothing — they are on different Windows drives — the result is
/// `to` itself, because no relative path leads there.
pub fn relative(from: &Path, to: &Path) -> String {
    let (from_parts, to_parts): (Vec<Component>, Vec<Component>) =
        (from.components().collect(), to.components().collect());
    let shared = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(left, right)| same_component(left, right))
        .count();
    if shared == 0 {
        return to.to_string_lossy().into_owned();
    }
    let up = from_parts[shared..].iter().map(|_| "..".to_owned());
    let down = to_parts[shared..]
        .iter()
        .map(|part| part.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<_>>().join(MAIN_SEPARATOR_STR)
}

/// The components of a path or pattern, split at `/` and at the platform's separator.
pub fn components(path: &str) -> Vec<&str> {
    path.split([MAIN_SEPARATOR, SLASH_CHAR]).collect()
}

/// A path's text with the platform's separator replaced by `/`, the separator ignore patterns
/// are written with.
pub fn slash_separated(path: &str) -> String {
    path.replace(MAIN_SEPARATOR, SLASH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn resolving_normalizes_dots_without_touching_the_file_system() {
        let base = Path::new("/work/repo");
        assert_eq!(resolve(base, "."), Path::new("/work/repo"));
        assert_eq!(
            resolve(base, "src/./a.py"),
            Path::new("/work/repo/src/a.py")
        );
        assert_eq!(
            resolve(base, "../other/a.py"),
            Path::new("/work/other/a.py")
        );
        assert_eq!(resolve(base, "/abs/x/../a.py"), Path::new("/abs/a.py"));
        assert_eq!(resolve(base, "../../../.."), Path::new("/"));
    }

    #[cfg(unix)]
    #[test]
    fn a_relative_path_climbs_out_of_the_base_and_descends_to_the_target() {
        let base = Path::new("/work/repo");
        assert_eq!(relative(base, Path::new("/work/repo/src/a.py")), "src/a.py");
        assert_eq!(
            relative(base, Path::new("/work/other/a.py")),
            "../other/a.py"
        );
        assert_eq!(relative(base, Path::new("/etc/a.py")), "../../etc/a.py");
        assert_eq!(relative(base, base), "");
    }

    // The expected values are what Node's `path.win32` functions return for the same arguments.
    #[cfg(windows)]
    #[test]
    fn resolving_on_windows_keeps_the_drive_and_accepts_both_separators() {
        let base = Path::new(r"C:\work\repo");
        assert_eq!(resolve(base, "."), Path::new(r"C:\work\repo"));
        assert_eq!(
            resolve(base, "src/./a.py"),
            Path::new(r"C:\work\repo\src\a.py")
        );
        assert_eq!(
            resolve(base, r"..\other\a.py"),
            Path::new(r"C:\work\other\a.py")
        );
        assert_eq!(resolve(base, r"\abs\x\..\a.py"), Path::new(r"C:\abs\a.py"));
        assert_eq!(resolve(base, r"..\..\..\.."), Path::new(r"C:\"));
        assert_eq!(resolve(base, r"D:\x\a.py"), Path::new(r"D:\x\a.py"));
    }

    #[cfg(windows)]
    #[test]
    fn a_relative_path_on_windows_uses_backslashes_and_ignores_letter_case() {
        let base = Path::new(r"C:\work\repo");
        let to = |path: &str| relative(base, Path::new(path));
        assert_eq!(to(r"C:\work\repo\src\a.py"), r"src\a.py");
        assert_eq!(to(r"C:\work\other\a.py"), r"..\other\a.py");
        assert_eq!(to(r"c:\WORK\repo\Src\A.py"), r"Src\A.py");
        assert_eq!(to(r"C:\a.py"), r"..\..\a.py");
        assert_eq!(to(r"C:\work\repo"), "");
        assert_eq!(to(r"D:\x\a.py"), r"D:\x\a.py", "another drive");
    }

    #[test]
    fn a_path_for_pattern_matching_is_slash_separated() {
        let native = ["src", "deep", "a.py"].join(MAIN_SEPARATOR_STR);
        assert_eq!(slash_separated(&native), "src/deep/a.py");
    }
}
