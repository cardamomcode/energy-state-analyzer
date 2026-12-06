//! # Paths
//!
//! Path arithmetic on text alone, with the results Node's `path.resolve` and `path.relative` give
//! on POSIX, because report paths and ignore matching are defined by them in the reference.
//!
//! assumption: paths use `/` as their separator. Windows drive letters and backslashes are not
//! handled yet.

use std::path::{Component, Path, PathBuf};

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

/// The slash-separated path that leads from the directory `from` to `to`; empty when they are
/// equal.
///
/// invariant: both arguments are absolute and normalized, as `resolve` returns them.
pub fn relative(from: &Path, to: &Path) -> String {
    let (from, to): (Vec<Component>, Vec<Component>) =
        (from.components().collect(), to.components().collect());
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(left, right)| left == right)
        .count();
    let up = from[shared..].iter().map(|_| "..".to_owned());
    let down = to[shared..]
        .iter()
        .map(|part| part.as_os_str().to_string_lossy().into_owned());
    up.chain(down).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
