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

/// The C++ standard headers, including the C compatibility headers.
const CPP_HEADERS: &str = "algorithm any array atomic barrier bit bitset charconv chrono codecvt compare complex concepts
    condition_variable coroutine deque exception execution expected filesystem format forward_list
    fstream functional future generator initializer_list iomanip ios iosfwd iostream istream iterator
    latch limits list locale map mdspan memory memory_resource mutex new numbers numeric optional
    ostream print queue random ranges ratio regex scoped_allocator semaphore set shared_mutex
    source_location span spanstream sstream stack stacktrace stdexcept stdfloat stop_token streambuf
    string string_view strstream syncstream system_error thread tuple type_traits typeindex typeinfo
    unordered_map unordered_set utility valarray variant vector version cassert cctype cerrno cfenv
    cfloat cinttypes climits clocale cmath csetjmp csignal cstdarg cstddef cstdint cstdio cstdlib
    cstring ctime cuchar cwchar cwctype assert.h ctype.h errno.h float.h inttypes.h limits.h math.h
    signal.h stdarg.h stddef.h stdint.h stdio.h stdlib.h string.h time.h";

/// Whether an included header, named without its brackets or quotes, is a C++ standard header.
pub fn is_cpp(source: &str) -> bool {
    CPP_HEADERS
        .split_ascii_whitespace()
        .any(|header| header == source)
}

/// Whether an Erlang include comes from one of the two applications every release contains.
pub fn is_erlang(source: &str) -> bool {
    matches!(source.split('/').next(), Some("kernel" | "stdlib"))
}

/// Whether a Rust path starts in one of the three crates every toolchain ships. Leading colons
/// (`::std`) are ignored.
pub fn is_rust(source: &str) -> bool {
    matches!(
        source.trim_start_matches(':').split(':').next(),
        Some("std" | "core" | "alloc")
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

    #[test]
    fn a_cpp_standard_header_is_recognized_by_its_exact_name() {
        for source in ["vector", "string_view", "cstdint", "stdio.h"] {
            assert!(is_cpp(source), "{source}");
        }
        for source in ["vector.h", "boost/optional.hpp", "<vector>", "unistd.h", ""] {
            assert!(!is_cpp(source), "{source}");
        }
    }

    #[test]
    fn an_erlang_include_from_kernel_or_stdlib_is_recognized_by_its_first_segment() {
        assert!(is_erlang("kernel/include/file.hrl"));
        assert!(is_erlang("stdlib/include/assert.hrl"));
        assert!(!is_erlang("eunit/include/eunit.hrl"));
        assert!(!is_erlang("records.hrl"));
    }

    #[test]
    fn a_rust_path_into_std_core_or_alloc_is_recognized_by_its_first_segment() {
        for source in ["std", "std::collections", "::core::fmt", "alloc::vec"] {
            assert!(is_rust(source), "{source}");
        }
        for source in ["stdx::io", "crate::std", "serde", ""] {
            assert!(!is_rust(source), "{source}");
        }
    }
}
