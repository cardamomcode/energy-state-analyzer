//! # Standard library
//!
//! Which import sources belong to a language's standard library. Dependency breadth leaves them
//! out: importing platform modules chooses no coupling a reader has to learn.

/// The public top-level modules of the CPython standard library, plus `__future__`.
///
/// decision: a fixed list and not a heuristic, because nothing in an import's spelling tells
/// `json` from an installed package. Modules removed in recent releases stay listed, so older
/// code reads the same way.
const PYTHON_MODULES: &str = "abc aifc antigravity argparse array ast asyncio atexit audioop base64 bdb binascii bisect
    builtins bz2 cProfile calendar cgi cgitb chunk cmath cmd code codecs codeop collections colorsys
    compileall concurrent configparser contextlib contextvars copy copyreg crypt csv ctypes curses
    dataclasses datetime dbm decimal difflib dis doctest email encodings ensurepip enum errno
    faulthandler fcntl filecmp fileinput fnmatch fractions ftplib functools gc genericpath getopt
    getpass gettext glob graphlib grp gzip hashlib heapq hmac html http idlelib imaplib imghdr
    importlib inspect io ipaddress itertools json keyword lib2to3 linecache locale logging lzma
    mailbox mailcap marshal math mimetypes mmap modulefinder msilib msvcrt multiprocessing netrc nis
    nntplib nt ntpath nturl2path numbers opcode operator optparse os ossaudiodev pathlib pdb pickle
    pickletools pipes pkgutil platform plistlib poplib posix posixpath pprint profile pstats pty pwd
    py_compile pyclbr pydoc pydoc_data pyexpat queue quopri random re readline reprlib resource
    rlcompleter runpy sched secrets select selectors shelve shlex shutil signal site smtplib sndhdr
    socket socketserver spwd sqlite3 sre_compile sre_constants sre_parse ssl stat statistics string
    stringprep struct subprocess sunau symtable sys sysconfig syslog tabnanny tarfile telnetlib
    tempfile termios textwrap this threading time timeit tkinter token tokenize tomllib trace
    traceback tracemalloc tty turtle turtledemo types typing unicodedata unittest urllib uu uuid venv
    warnings wave weakref webbrowser winreg winsound wsgiref xdrlib xml xmlrpc zipapp zipfile
    zipimport zlib zoneinfo __future__";

/// Whether an absolute Python import draws from the standard library, judged by its top-level
/// package. A relative import (`.sibling`) has an empty top-level package and never does.
pub fn is_python(source: &str) -> bool {
    let top_level = source.split('.').next().unwrap_or_default();
    PYTHON_MODULES
        .split_ascii_whitespace()
        .any(|module| module == top_level)
}

/// The Node.js built-in modules that can be imported without the `node:` prefix.
const NODE_MODULES: &str =
    "assert async_hooks buffer child_process cluster console constants crypto dgram
    diagnostics_channel dns domain events fs http http2 https inspector module net os path
    perf_hooks process punycode querystring readline repl stream string_decoder sys timers tls
    trace_events tty url util v8 vm wasi worker_threads zlib";
const NODE_PREFIX: &str = "node:";

/// Whether a TypeScript import source, quotes included or not, is a Node.js built-in: one with
/// the `node:` prefix, or a listed module by its bare name or a subpath of it (`fs/promises`).
pub fn is_node(source: &str) -> bool {
    let specifier = source.trim_matches(['\'', '"', '`']);
    let package = specifier.split('/').next().unwrap_or_default();
    specifier.starts_with(NODE_PREFIX)
        || NODE_MODULES
            .split_ascii_whitespace()
            .any(|module| module == package)
}

/// Whether a namespace is one of `roots` or a dotted descendant of one.
fn is_under(roots: &[&str], source: &str) -> bool {
    roots.iter().any(|root| {
        source
            .strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    })
}

/// Whether a Kotlin import draws from the Kotlin standard library or the Java platform packages
/// it runs on.
pub fn is_kotlin(source: &str) -> bool {
    is_under(&["kotlin", "java", "javax"], source)
}

/// Whether a namespace belongs to the .NET base class library or the F# core library. A
/// `global.` qualifier is ignored wherever it stands.
pub fn is_dotnet(source: &str) -> bool {
    is_under(
        &["System", "Microsoft.FSharp", "FSharp.Core"],
        &source.replace("global.", ""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_judged_by_its_top_level_package() {
        assert!(is_python("os") && is_python("os.path") && is_python("__future__"));
        assert!(!is_python("requests") && !is_python(".os") && !is_python("osx") && !is_python(""));
    }

    #[test]
    fn a_node_builtin_is_recognized_by_prefix_bare_name_or_subpath_with_or_without_quotes() {
        for source in [
            "\"node:anything\"",
            "'fs'",
            "`path`",
            "fs/promises",
            "\"util\"",
        ] {
            assert!(is_node(source), "{source}");
        }
        for source in ["'react'", "\"./fs\"", "'@scope/fs'", "'fsx'", ""] {
            assert!(!is_node(source), "{source}");
        }
    }

    #[test]
    fn a_kotlin_or_java_platform_package_is_recognized_by_its_root() {
        for source in ["kotlin", "kotlin.collections", "java.util", "javax.inject"] {
            assert!(is_kotlin(source), "{source}");
        }
        for source in ["kotlinx.coroutines", "javafx.scene", "com.kotlin", ""] {
            assert!(!is_kotlin(source), "{source}");
        }
    }

    #[test]
    fn a_dotnet_namespace_is_recognized_by_its_root_with_or_without_a_global_qualifier() {
        for source in [
            "System",
            "System.Text.Json",
            "global.System.IO",
            "FSharp.Core",
        ] {
            assert!(is_dotnet(source), "{source}");
        }
        for source in ["Systems", "Microsoft.Extensions", "Newtonsoft.Json", ""] {
            assert!(!is_dotnet(source), "{source}");
        }
    }
}
