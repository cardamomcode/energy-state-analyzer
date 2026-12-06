//! # Grammar
//!
//! The supported grammars and the file-name rule that selects one.

use tree_sitter::Language;

/// One bundled tree-sitter grammar. TypeScript and TSX are separate grammars of one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Grammar {
    Python,
    FSharp,
    TypeScript,
    Tsx,
    Kotlin,
    Cpp,
    CSharp,
    Erlang,
    Rust,
}

/// File-name suffix to grammar.
///
/// invariant: the same pairs as `suffixToLanguageId` in `src/Core/SupportedFiles.fs`; a test
/// compares the two while both exist.
/// decision: C (`.c`, `.i`), CUDA, and Objective-C++ suffixes are absent on purpose — they are not
/// routed to the C++ grammar.
const SUFFIXES: [(&str, Grammar); 37] = [
    (".py", Grammar::Python),
    (".fs", Grammar::FSharp),
    (".fsx", Grammar::FSharp),
    (".fsi", Grammar::FSharp),
    (".ts", Grammar::TypeScript),
    (".tsx", Grammar::Tsx),
    (".cs", Grammar::CSharp),
    (".csx", Grammar::CSharp),
    (".erl", Grammar::Erlang),
    (".hrl", Grammar::Erlang),
    (".rs", Grammar::Rust),
    (".kt", Grammar::Kotlin),
    (".kts", Grammar::Kotlin),
    (".cpp", Grammar::Cpp),
    (".cppm", Grammar::Cpp),
    (".cc", Grammar::Cpp),
    (".ccm", Grammar::Cpp),
    (".cxx", Grammar::Cpp),
    (".cxxm", Grammar::Cpp),
    (".c++", Grammar::Cpp),
    (".c++m", Grammar::Cpp),
    (".hpp", Grammar::Cpp),
    (".hh", Grammar::Cpp),
    (".hxx", Grammar::Cpp),
    (".h++", Grammar::Cpp),
    (".h", Grammar::Cpp),
    (".ii", Grammar::Cpp),
    (".ino", Grammar::Cpp),
    (".inl", Grammar::Cpp),
    (".ipp", Grammar::Cpp),
    (".ixx", Grammar::Cpp),
    (".mpp", Grammar::Cpp),
    (".mxx", Grammar::Cpp),
    (".tpp", Grammar::Cpp),
    (".txx", Grammar::Cpp),
    (".hpp.in", Grammar::Cpp),
    (".h.in", Grammar::Cpp),
];

impl Grammar {
    /// Every grammar, in the order the reference registry lists them.
    pub const ALL: [Grammar; 9] = [
        Grammar::Python,
        Grammar::FSharp,
        Grammar::TypeScript,
        Grammar::Tsx,
        Grammar::Kotlin,
        Grammar::Cpp,
        Grammar::CSharp,
        Grammar::Erlang,
        Grammar::Rust,
    ];

    /// The grammar for a file name or path, or `None` when its suffix is not supported.
    ///
    /// invariant: the longest matching suffix wins and letter case is ignored, so `config.hpp.in`
    /// and `MAIN.PY` resolve as they do in the reference CLI.
    pub fn for_file_name(file_name: &str) -> Option<Grammar> {
        SUFFIXES
            .iter()
            .filter(|(suffix, _)| ends_with_ignoring_ascii_case(file_name, suffix))
            .max_by_key(|(suffix, _)| suffix.len())
            .map(|(_, grammar)| *grammar)
    }

    /// The VS Code language identifier whose documents this grammar parses.
    pub fn language_id(self) -> &'static str {
        match self {
            Grammar::Python => "python",
            Grammar::FSharp => "fsharp",
            Grammar::TypeScript => "typescript",
            Grammar::Tsx => "typescriptreact",
            Grammar::Kotlin => "kotlin",
            Grammar::Cpp => "cpp",
            Grammar::CSharp => "csharp",
            Grammar::Erlang => "erlang",
            Grammar::Rust => "rust",
        }
    }

    /// The name of the bundled WebAssembly build of this grammar in `grammars/`.
    pub fn wasm_file_name(self) -> &'static str {
        match self {
            Grammar::Python => "tree-sitter-python.wasm",
            Grammar::FSharp => "tree-sitter-fsharp.wasm",
            Grammar::TypeScript => "tree-sitter-typescript.wasm",
            Grammar::Tsx => "tree-sitter-tsx.wasm",
            Grammar::Kotlin => "tree-sitter-kotlin.wasm",
            Grammar::Cpp => "tree-sitter-cpp.wasm",
            Grammar::CSharp => "tree-sitter-c-sharp.wasm",
            Grammar::Erlang => "tree-sitter-erlang.wasm",
            Grammar::Rust => "tree-sitter-rust.wasm",
        }
    }

    /// The compiled grammar for the tree-sitter runtime, or `None` when this build leaves the
    /// language out.
    ///
    /// decision: each language is a cargo feature, all on by default. A WebAssembly module is
    /// built with one, so it carries one grammar; the file-suffix table stays whole either way.
    pub fn compiled(self) -> Option<Language> {
        match self {
            #[cfg(feature = "python")]
            Grammar::Python => Some(tree_sitter_python::LANGUAGE.into()),
            // decision: `.fsi` signature files use the implementation grammar, as the reference
            // does; the crate's separate signature grammar has no bundled counterpart.
            #[cfg(feature = "fsharp")]
            Grammar::FSharp => Some(tree_sitter_fsharp::LANGUAGE_FSHARP.into()),
            #[cfg(feature = "typescript")]
            Grammar::TypeScript => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
            #[cfg(feature = "typescript")]
            Grammar::Tsx => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
            #[cfg(feature = "kotlin")]
            Grammar::Kotlin => Some(tree_sitter_kotlin_ng::LANGUAGE.into()),
            #[cfg(feature = "cpp")]
            Grammar::Cpp => Some(tree_sitter_cpp::LANGUAGE.into()),
            #[cfg(feature = "csharp")]
            Grammar::CSharp => Some(tree_sitter_c_sharp::LANGUAGE.into()),
            #[cfg(feature = "erlang")]
            Grammar::Erlang => Some(tree_sitter_erlang::LANGUAGE.into()),
            #[cfg(feature = "rust")]
            Grammar::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
            // Reached only in a build that leaves a language out.
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }

    /// The compiled grammar for the tree-sitter runtime.
    ///
    /// invariant: callers in a build that leaves languages out check `compiled` first; asking
    /// for a grammar the build lacks is a programming error.
    pub fn language(self) -> Language {
        self.compiled()
            .expect("the grammar is compiled into this build")
    }
}

fn ends_with_ignoring_ascii_case(text: &str, suffix: &str) -> bool {
    let (text, suffix) = (text.as_bytes(), suffix.as_bytes());
    text.len() >= suffix.len() && text[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use super::*;

    #[test]
    fn a_file_name_selects_its_grammar_by_suffix() {
        let expected = [
            ("src/app.py", Some(Grammar::Python)),
            ("Component.tsx", Some(Grammar::Tsx)),
            ("index.ts", Some(Grammar::TypeScript)),
            ("Api.fsi", Some(Grammar::FSharp)),
            ("build.gradle.kts", Some(Grammar::Kotlin)),
            ("MAIN.PY", Some(Grammar::Python)),
            ("config.hpp.in", Some(Grammar::Cpp)),
            ("config.h.in", Some(Grammar::Cpp)),
            ("config.py.in", None),
            ("main.c", None),
            ("view.mm", None),
            ("py", None),
            ("", None),
        ];
        for (file_name, grammar) in expected {
            assert_eq!(Grammar::for_file_name(file_name), grammar, "{file_name:?}");
        }
    }

    /// Guards the two suffix tables against drifting apart while the F# registry exists. Delete
    /// this test, not the table, when `src/Core/SupportedFiles.fs` is retired.
    #[test]
    fn the_suffix_table_equals_the_reference_registry() {
        let registry =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/Core/SupportedFiles.fs");
        let text = fs::read_to_string(registry).unwrap();
        let reference: BTreeSet<(String, String)> = text
            .lines()
            .filter_map(|line| {
                let mut quoted = line.trim().split('"');
                match (
                    quoted.next(),
                    quoted.next(),
                    quoted.next(),
                    quoted.next(),
                    quoted.next(),
                ) {
                    (Some(""), Some(suffix), Some(", "), Some(id), Some(""))
                        if suffix.starts_with('.') =>
                    {
                        Some((suffix.to_owned(), id.to_owned()))
                    }
                    _ => None,
                }
            })
            .collect();
        let ours: BTreeSet<(String, String)> = SUFFIXES
            .iter()
            .map(|(suffix, grammar)| (suffix.to_string(), grammar.language_id().to_owned()))
            .collect();

        assert_eq!(ours.len(), SUFFIXES.len(), "a suffix is listed twice");
        assert_eq!(ours, reference);
    }

    #[test]
    fn every_grammar_has_a_bundled_wasm_counterpart() {
        let grammars = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../grammars");
        for grammar in Grammar::ALL {
            assert!(
                grammars.join(grammar.wasm_file_name()).is_file(),
                "{grammar:?}"
            );
        }
    }
}
