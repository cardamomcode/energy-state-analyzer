// # StandardLibrary
//
// Standard-library recognition tells dependency breadth which imports name the platform every file of
// a language already stands on, and which name project or third-party modules. Each predicate reads the
// adapter-normalized import source text only; nothing is resolved, so a local module that shadows a
// standard name is read as the standard one.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.StandardLibrary

/// Split a whitespace-separated name list written as one readable literal.
let private names (text: string) : Set<string> =
    text.Split([| ' '; '\n'; '\r' |], System.StringSplitOptions.RemoveEmptyEntries)
    |> Set.ofArray

/// Public top-level modules of the CPython standard library, plus `__future__`.
///
/// decision: a fixed list instead of a heuristic, because nothing in an import's spelling separates
/// `json` from an installed package. Modules removed in recent releases stay listed so older code
/// reads the same way.
let private pythonModules =
    names
        """abc aifc antigravity argparse array ast asyncio atexit audioop base64 bdb binascii bisect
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
        zipimport zlib zoneinfo __future__"""

/// Recognize an absolute Python import whose top-level package belongs to the standard library.
let isPython (source: string) : bool =
    pythonModules.Contains(source.Split('.').[0])

/// Node.js built-in modules that can be imported without the `node:` prefix.
let private nodeModules =
    names
        """assert async_hooks buffer child_process cluster console constants crypto dgram
        diagnostics_channel dns domain events fs http http2 https inspector module net os path
        perf_hooks process punycode querystring readline repl stream string_decoder sys timers tls
        trace_events tty url util v8 vm wasi worker_threads zlib"""

/// Recognize a Node.js built-in by its `node:` prefix or its bare name, including subpaths such as
/// `fs/promises`.
let isTypeScript (source: string) : bool =
    let specifier = source.Trim([| '\''; '"'; '`' |])

    specifier.StartsWith("node:", System.StringComparison.Ordinal)
    || nodeModules.Contains(specifier.Split('/').[0])

/// Recognize a namespace by its root or by any dotted descendant of that root.
let private isUnder (roots: string list) (source: string) : bool =
    roots
    |> List.exists (fun root -> source = root || source.StartsWith(root + ".", System.StringComparison.Ordinal))

/// Recognize the .NET base class library and the F# core library.
let isDotNet (source: string) : bool =
    isUnder [ "System"; "Microsoft.FSharp"; "FSharp.Core" ] (source.Replace("global.", ""))

/// Recognize the Kotlin standard library and the Java platform packages it runs on.
let isKotlin (source: string) : bool =
    isUnder [ "kotlin"; "java"; "javax" ] source

/// Recognize the three crates every Rust toolchain ships.
let isRust (source: string) : bool =
    List.contains (source.TrimStart(':').Split(':').[0]) [ "std"; "core"; "alloc" ]

/// C++ standard headers, including the C compatibility headers.
let private cppHeaders =
    names
        """algorithm any array atomic barrier bit bitset charconv chrono codecvt compare complex concepts
        condition_variable coroutine deque exception execution expected filesystem format forward_list
        fstream functional future generator initializer_list iomanip ios iosfwd iostream istream iterator
        latch limits list locale map mdspan memory memory_resource mutex new numbers numeric optional
        ostream print queue random ranges ratio regex scoped_allocator semaphore set shared_mutex
        source_location span spanstream sstream stack stacktrace stdexcept stdfloat stop_token streambuf
        string string_view strstream syncstream system_error thread tuple type_traits typeindex typeinfo
        unordered_map unordered_set utility valarray variant vector version cassert cctype cerrno cfenv
        cfloat cinttypes climits clocale cmath csetjmp csignal cstdarg cstddef cstdint cstdio cstdlib
        cstring ctime cuchar cwchar cwctype assert.h ctype.h errno.h float.h inttypes.h limits.h math.h
        signal.h stdarg.h stddef.h stdint.h stdio.h stdlib.h string.h time.h"""

/// Recognize a C++ standard header by name.
let isCPlusPlus (source: string) : bool = cppHeaders.Contains source

/// Recognize an Erlang include from the two applications every release contains.
let isErlang (source: string) : bool =
    List.contains (source.Split('/').[0]) [ "kernel"; "stdlib" ]
