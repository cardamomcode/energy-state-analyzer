//! # esa-trees
//!
//! The native half of the tree parity check (`tree-parity.sh`). It decides which files are
//! compared, writes broken variants of them so error recovery is compared too, and writes the
//! outline of each file's native parse tree. `dump-wasm.mjs` writes the outlines of the bundled
//! WebAssembly grammars for the same list, and the two output directories are then compared.
//!
//! The file list passes between the steps on standard input, one `<wasm file>\t<path>` line per
//! file, so both halves parse exactly the same files with the corresponding grammars.

use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use esa_grammars::{Grammar, ParsedSource, outline};

const USAGE: &str = "\
Usage: esa-trees list <root>...     print `<wasm file>\\t<path>` for every supported file
       esa-trees break <out-dir>    write broken variants of the files listed on stdin
       esa-trees dump <out-dir>     write `<path>.tree` for the files listed on stdin";

/// Directory names never walked into: dependencies, build output, and version control.
const PRUNED_DIRECTORIES: [&str; 9] = [
    "node_modules",
    "target",
    ".git",
    "fable-out",
    "fable-tests",
    "dist",
    "out",
    "bin",
    "obj",
];

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let result = match arguments.split_first() {
        Some((command, roots)) if command == "list" && !roots.is_empty() => list(roots),
        Some((command, [out])) if command == "break" => {
            listed_files().and_then(|files| break_all(&files, out))
        }
        Some((command, [out])) if command == "dump" => {
            listed_files().and_then(|files| dump_all(&files, out))
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("esa-trees: {problem}");
            ExitCode::from(2)
        }
    }
}

/// A path that stays below the directory it is joined to.
///
/// invariant: relative with only normal components — outlines and broken variants are written at
/// `<out-dir>/<path>`, so an absolute or `..` path would write outside the output directory.
fn contained(path: &str) -> Result<&Path, String> {
    let candidate = Path::new(path);
    let normal = candidate
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if normal && !path.is_empty() {
        Ok(candidate)
    } else {
        Err(format!(
            "path {path:?} must be relative and free of '.' and '..'"
        ))
    }
}

fn io_problem(path: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

fn list(roots: &[String]) -> Result<(), String> {
    let mut files = Vec::new();
    for root in roots {
        collect(contained(root)?, &mut files)?;
    }
    for (grammar, path) in files {
        println!("{}\t{}", grammar.wasm_file_name(), path.display());
    }
    Ok(())
}

/// Every supported file under `directory`, in name order.
fn collect(directory: &Path, files: &mut Vec<(Grammar, PathBuf)>) -> Result<(), String> {
    let entries: Result<Vec<_>, _> = fs::read_dir(directory)
        .map_err(io_problem(directory))?
        .collect();
    let mut paths: Vec<PathBuf> = entries
        .map_err(io_problem(directory))?
        .iter()
        .map(fs::DirEntry::path)
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            if !PRUNED_DIRECTORIES.contains(&name.as_str()) {
                collect(&path, files)?;
            }
        } else if let Some(grammar) = Grammar::for_file_name(&name) {
            files.push((grammar, path));
        }
    }
    Ok(())
}

/// The files named on standard input, each with the grammar its name selects.
fn listed_files() -> Result<Vec<(Grammar, PathBuf)>, String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("stdin: {error}"))?;
    text.lines()
        .map(|line| {
            let (_, path) = line
                .split_once('\t')
                .ok_or_else(|| format!("not a list line: {line:?}"))?;
            let grammar =
                Grammar::for_file_name(path).ok_or_else(|| format!("unsupported file: {path}"))?;
            Ok((grammar, contained(path)?.to_owned()))
        })
        .collect()
}

fn write_below(out: &Path, path: &Path, text: &str) -> Result<(), String> {
    let target = out.join(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(io_problem(parent))?;
    }
    fs::write(&target, text).map_err(io_problem(&target))
}

fn dump_all(files: &[(Grammar, PathBuf)], out: &str) -> Result<(), String> {
    for (grammar, path) in files {
        let text = fs::read_to_string(path).map_err(io_problem(path))?;
        let parsed = ParsedSource::parse(*grammar, &text)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let tree_path = PathBuf::from(format!("{}.tree", path.display()));
        write_below(Path::new(out), &tree_path, &outline(&parsed))?;
    }
    println!("native: {} trees", files.len());
    Ok(())
}

fn break_all(files: &[(Grammar, PathBuf)], out: &str) -> Result<(), String> {
    for (_, path) in files {
        let text = fs::read_to_string(path).map_err(io_problem(path))?;
        for (name, broken) in broken_variants(&text) {
            write_below(&Path::new(out).join(name), path, &broken)?;
        }
    }
    Ok(())
}

const DROP_EVERY: usize = 7;
const DROP_OFFSET: usize = 3;
const UNBRACE_EVERY: usize = 5;
const UNBRACE_OFFSET: usize = 2;
const STRAY_OPENERS: &str = "((( {";

/// Four deterministic ways of damaging a text, each likely to leave it syntactically invalid in
/// any of the supported languages.
///
/// decision: the fixtures are almost all valid code, and valid code never exercises error
/// recovery — the one place the native and WebAssembly parsers were found to disagree. Damage is
/// line-based and language-agnostic so one rule covers every grammar.
fn broken_variants(text: &str) -> [(&'static str, String); 4] {
    let lines: Vec<&str> = text.split('\n').collect();
    let middle = lines.len() / 2;
    let numbered = || lines.iter().enumerate();

    let truncated = lines[..middle.max(1)].join("\n");
    let lines_dropped: Vec<&str> = numbered()
        .filter(|(index, _)| index % DROP_EVERY != DROP_OFFSET)
        .map(|(_, line)| *line)
        .collect();
    let stray: Vec<&str> = lines[..middle]
        .iter()
        .copied()
        .chain([STRAY_OPENERS])
        .chain(lines[middle..].iter().copied())
        .collect();
    let unbraced: Vec<String> = numbered()
        .map(
            |(index, line)| match index % UNBRACE_EVERY == UNBRACE_OFFSET {
                true => line.replacen('}', "", 1),
                false => (*line).to_owned(),
            },
        )
        .collect();

    [
        ("truncated", truncated),
        ("lines-dropped", lines_dropped.join("\n")),
        ("stray-openers", stray.join("\n")),
        ("unbraced", unbraced.join("\n")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_variant_damages_the_text_in_its_own_way() {
        let text = "a {\nb }\nc }\nd\ne\nf";
        let variants = broken_variants(text);

        assert_eq!(variants[0], ("truncated", "a {\nb }\nc }".to_owned()));
        assert_eq!(
            variants[1],
            ("lines-dropped", "a {\nb }\nc }\ne\nf".to_owned())
        );
        assert_eq!(
            variants[2],
            ("stray-openers", "a {\nb }\nc }\n((( {\nd\ne\nf".to_owned())
        );
        assert_eq!(
            variants[3],
            ("unbraced", "a {\nb }\nc \nd\ne\nf".to_owned())
        );
    }

    #[test]
    fn a_one_line_text_keeps_its_line_when_truncated() {
        assert_eq!(broken_variants("only")[0].1, "only");
    }

    #[test]
    fn only_paths_that_stay_below_the_output_directory_are_accepted() {
        assert!(contained("src/test/a.py").is_ok());
        for escaping in ["/etc/passwd", "../a.py", "a/../../b.py", "./a.py", ""] {
            assert!(contained(escaping).is_err(), "{escaping:?}");
        }
    }
}
