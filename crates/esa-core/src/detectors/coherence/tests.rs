//! Scenarios for the coherence detector as a whole, on Python source.

use std::fmt::Write;

use super::coherence;
use crate::analyze::SourceFile;
use crate::detectors::test_support::python_findings_in;
use crate::options::{CoherenceOptions, Options};
use crate::violation::Severity;

const UNRELATED: [&str; 16] = [
    "load", "save", "parse", "render", "encode", "decode", "hash", "sign", "verify", "ping",
    "sleep", "retry", "flush", "merge", "split", "count",
];

/// The findings as `(line, severity, message)`.
fn found_in(file: SourceFile) -> Vec<(usize, Severity, String)> {
    python_findings_in(file.name, coherence, file.text, &Options::default())
        .into_iter()
        .map(|finding| (finding.line, finding.severity, finding.message))
        .collect()
}

fn found(source: &str) -> Vec<(usize, Severity, String)> {
    found_in(SourceFile {
        name: "module.py",
        text: source,
    })
}

/// One function per name, each with the given parameter list and an empty body.
fn functions_taking(names: &[&str], parameters: &str) -> String {
    names.iter().fold(String::new(), |mut source, name| {
        let _ = write!(source, "def {name}({parameters}):\n    pass\n\n");
        source
    })
}

/// One function per name, each without parameters and with an empty body.
fn functions(names: &[&str]) -> String {
    functions_taking(names, "")
}

fn numbered(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|index| format!("{prefix}{index}")).collect()
}

fn borrowed(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

#[test]
fn many_unrelated_functions_are_sprawl_and_twelve_are_allowed() {
    assert!(found(&functions(&UNRELATED[..12])).is_empty());
    assert_eq!(
        found(&functions(&UNRELATED[..13])),
        [(
            0,
            Severity::Medium,
            "File coherence warning: 13 functions in one file. None of them reference one another. If the groups belong to distinct domains, move them into existing cohesive modules; a new file only helps if it does not relocate the same imports and coupling.".to_owned()
        )]
    );
}

/// The severities of the findings for `source` in the file `name` under changed coherence options.
fn severities_with(name: &str, coherence_options: CoherenceOptions, source: &str) -> Vec<Severity> {
    let options = Options {
        coherence: coherence_options,
        ..Options::default()
    };
    python_findings_in(name, coherence, source, &options)
        .into_iter()
        .map(|finding| finding.severity)
        .collect()
}

#[test]
fn the_function_count_options_move_where_sprawl_begins_and_where_it_is_high() {
    let source = functions(&UNRELATED[..8]);
    let defaults = CoherenceOptions::default();
    let generic = |count| CoherenceOptions {
        generic_function_count: count,
        ..defaults
    };
    let helper = |allowed, high| CoherenceOptions {
        utils_file_function_count: allowed,
        high_function_count: high,
        ..defaults
    };

    assert!(severities_with("module.py", generic(8), &source).is_empty());
    assert_eq!(
        severities_with("module.py", generic(7), &source),
        [Severity::Medium]
    );
    // A helper file admits a grab-bag, so a count over the high bar is high.
    assert_eq!(
        severities_with("utils.py", helper(7, 7), &source),
        [Severity::High]
    );
    assert_eq!(
        severities_with("utils.py", helper(7, 8), &source),
        [Severity::Medium]
    );
}

#[test]
fn a_shared_name_word_or_mutual_references_make_one_domain() {
    let prefixed = numbered("parse_", 13);
    assert!(found(&functions(&borrowed(&prefixed))).is_empty());

    let chain: String = (0..13).fold(String::new(), |mut source, index| {
        let _ = write!(
            source,
            "def {}():\n    {}()\n\n",
            UNRELATED[index],
            UNRELATED[(index + 1) % 13]
        );
        source
    });
    assert!(found(&chain).is_empty());
}

#[test]
fn the_message_names_the_groups_that_reference_one_another() {
    let source = format!(
        "def load():\n    save()\n    parse()\n\ndef save():\n    pass\n\ndef parse():\n    pass\n\ndef render():\n    encode()\n\n{}",
        functions(&UNRELATED[4..13])
    );
    let messages: Vec<String> = found(&source)
        .into_iter()
        .map(|(_, _, message)| message)
        .collect();

    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].contains("They form 10 groups that never reference one another; the largest are {load, save, parse} and {render, encode}, and 8 stand alone."),
        "{}",
        messages[0]
    );
}

#[test]
fn measured_type_diversity_is_named_and_makes_a_large_count_high() {
    let source: String =
        UNRELATED
            .iter()
            .enumerate()
            .fold(String::new(), |mut source, (index, name)| {
                let _ = write!(
                    source,
                    "def {name}(value: Kind{}) -> Kind{index}:\n    pass\n\n",
                    index % 2
                );
                source
            });
    let diverse = found(&source);

    assert_eq!(diverse.len(), 1);
    assert_eq!(diverse[0].1, Severity::High);
    assert!(
        diverse[0].2.starts_with("File coherence warning: 16 functions in one file spanning 16 unrelated types (most used: Kind0 ×8, Kind1 ×8, Kind10 ×1). None of them reference one another."),
        "{}",
        diverse[0].2
    );
    assert!(found(&functions_taking(&UNRELATED, "order: Order")).is_empty());
    // Without annotations nothing is measured, so the same count stays medium.
    assert_eq!(found(&functions(&UNRELATED))[0].1, Severity::Medium);
}

#[test]
fn the_type_options_decide_whether_diversity_is_measured() {
    let source: String =
        UNRELATED
            .iter()
            .enumerate()
            .fold(String::new(), |mut source, (index, name)| {
                let _ = write!(
                    source,
                    "def {name}(value: Kind{}) -> Kind{index}:\n    pass\n\n",
                    index % 2
                );
                source
            });
    let defaults = CoherenceOptions::default();

    assert_eq!(
        severities_with("module.py", defaults, &source),
        [Severity::High]
    );
    // Tolerating any number of types per callable means the types are not a reason to report.
    let tolerant = CoherenceOptions {
        max_type_diversity_ratio: 100.0,
        ..defaults
    };
    assert!(severities_with("module.py", tolerant, &source).is_empty());
    // Asking for more typed callables than there can be leaves no verdict.
    let unproven = CoherenceOptions {
        min_typed_coverage: 1.5,
        ..defaults
    };
    assert_eq!(
        severities_with("module.py", unproven, &source),
        [Severity::Medium]
    );
}

#[test]
fn a_helper_file_name_lowers_the_bar_and_overrides_cohesion() {
    let nine = numbered("parse_", 9);
    let sixteen = numbered("parse_", 16);
    assert!(found(&functions(&borrowed(&nine))).is_empty());

    let in_helper_file = found_in(SourceFile {
        name: "pkg/string_utils.py",
        text: &functions(&borrowed(&nine)),
    });
    assert_eq!(in_helper_file.len(), 1);
    assert_eq!(in_helper_file[0].1, Severity::Medium);
    assert_eq!(
        found_in(SourceFile {
            name: "pkg/string_utils.py",
            text: &functions(&borrowed(&sixteen)),
        })[0]
            .1,
        Severity::High
    );
}

#[test]
fn spellings_of_one_name_nested_functions_and_methods_are_not_counted() {
    let overloads = format!(
        "{}{}",
        functions(&["convert"; 13]),
        functions(&UNRELATED[..11])
    );
    assert!(found(&overloads).is_empty());

    let nested = format!(
        "{}def outer():\n    def a():\n        pass\n    def b():\n        pass\n",
        functions(&UNRELATED[..11])
    );
    assert!(found(&nested).is_empty());

    let with_bound_lambda = format!("{}extra = lambda: None\n", functions(&UNRELATED[..12]));
    assert_eq!(found(&with_bound_lambda).len(), 1);
}

/// A function with a docstring, a comment, and `statements` lines of code after its header.
fn long_function(name: &str, statements: usize) -> String {
    let body: String = (0..statements)
        .map(|index| format!("    step{index}()\n\n"))
        .collect();
    format!("def {name}():\n    \"\"\"Doc.\n\n    More.\n    \"\"\"\n    # note\n{body}\n")
}

#[test]
fn too_many_large_functions_are_reported_at_the_first_with_the_longest_named() {
    let sizes = [20, 22, 21, 30, 20, 25];
    let six: String = sizes
        .iter()
        .enumerate()
        .map(|(index, size)| long_function(&format!("step_{index}"), *size))
        .collect();
    // Twenty statements and the header are 21 lines of code; the docstring and comment do not count.
    assert_eq!(
        found(&six),
        [(
            0,
            Severity::Medium,
            "6 functions exceed 20 lines of code; the longest are step_3 (31), step_5 (26), step_1 (23). Large functions carry more complexity than function count alone suggests.".to_owned()
        )]
    );

    let five: String = (0..5)
        .map(|index| long_function(&format!("step_{index}"), 20))
        .collect();
    assert!(found(&format!("{five}{}", long_function("step_5", 19))).is_empty());

    let eight: String = (0..8)
        .map(|index| long_function(&format!("step_{index}"), 20))
        .collect();
    assert_eq!(found(&eight)[0].1, Severity::High);
}

#[test]
fn unrelated_classes_are_reported_and_any_relationship_joins_them() {
    let two = "class Invoice:\n    pass\n\nclass Parser:\n    pass\n";
    assert_eq!(
        found(two),
        [(
            0,
            Severity::Medium,
            "File coherence warning: 2 classes in one file split into 2 unrelated groups: {Invoice} vs {Parser}. These share no inheritance, type relationship, reference to one another, or naming pattern — each group likely belongs in its own file.".to_owned()
        )]
    );

    let three =
        format!("{two}\nclass Socket(Stream):\n    pass\n\nclass Pipe(Stream):\n    pass\n");
    let split = found(&three);
    assert_eq!(split[0].1, Severity::High);
    assert!(split[0].2.contains("4 classes in one file split into 3 unrelated groups: {Socket, Pipe} vs {Invoice} vs {Parser}."), "{}", split[0].2);

    let inherits = "class Base:\n    pass\n\nclass Child(Base):\n    pass\n";
    let signature =
        "class Token:\n    pass\n\nclass Source:\n    def make(self) -> Token:\n        pass\n";
    let body =
        "class Token:\n    pass\n\nclass Source:\n    def make(self):\n        return Token()\n";
    let affix = "class ParseError:\n    pass\n\nclass RenderError:\n    pass\n";
    for related in [inherits, signature, body, affix] {
        assert!(found(related).is_empty(), "{related}");
    }
}

/// A class with `count` methods, each taking a parameter of its own type.
fn class_with_methods(count: usize, decorator: &str) -> String {
    (0..count).fold("class Manager:\n".to_owned(), |mut source, index| {
        let _ = write!(
            source,
            "{decorator}    def method{index}(self, value: Kind{index}) -> None:\n        pass\n\n"
        );
        source
    })
}

#[test]
fn a_class_with_many_methods_over_unrelated_types_is_a_god_class() {
    assert!(found(&class_with_methods(15, "")).is_empty());
    assert_eq!(
        found(&class_with_methods(16, "")),
        [(
            0,
            Severity::Medium,
            "File coherence warning: this class has 16 methods spanning 16 unrelated types. Its methods touch too many distinct concerns to be one responsibility — consider splitting it, or confirm these are one cohesive API (e.g. a tagged union of combinators over a single domain type).".to_owned()
        )]
    );
    assert_eq!(found(&class_with_methods(26, ""))[0].1, Severity::High);
    assert!(found(&class_with_methods(16, "    @staticmethod\n")).is_empty());
}

#[test]
fn import_findings_are_reported_at_the_import_that_causes_them() {
    let names = numbered("name", 20);
    let fan_out = format!(
        "import os\nfrom pkg.api import {}\n",
        names[..10].join(", ")
    );
    assert_eq!(
        found(&fan_out),
        [(
            1,
            Severity::Medium,
            "Import member fan-out: 10 declarations from pkg.api enter this file's local vocabulary. This is a broad API surface even though it is one dependency; review whether it is an intentional composition boundary, otherwise depend on a smaller cohesive API. Do not replace explicit imports with a wildcard import.".to_owned()
        )]
    );
    assert_eq!(
        found(&format!(
            "from pkg.api import (\n    {},\n)\n",
            names.join(",\n    ")
        ))[0]
            .1,
        Severity::High
    );

    let wildcards = "import os\nfrom a import *\nfrom b.c import *\nfrom a import *\n";
    assert_eq!(
        found(wildcards),
        [(
            1,
            Severity::Medium,
            "Import scope pollution: a wildcard import makes an entire external scope available without qualification (a, b.c). Prefer explicit imports so symbol origins and collisions remain visible.".to_owned()
        )]
    );
}

#[test]
fn import_breadth_counts_distinct_modules_outside_the_standard_library() {
    let modules = |count: usize| -> String {
        (0..count)
            .map(|index| format!("import pkg.part{index}\n"))
            .collect()
    };
    let standard = "import os\nimport sys, json\nfrom typing import Any\n";
    assert!(found(&format!("{standard}{}{}", modules(10), modules(10))).is_empty());

    let broad = found(&format!("{standard}{}import other\n", modules(10)));
    assert_eq!(broad.len(), 1);
    assert_eq!((broad[0].0, broad[0].1), (0, Severity::Medium));
    assert!(
        broad[0].2.starts_with("Import sprawl: 11 distinct modules beyond the standard library create a broad dependency surface. Most come from pkg (10). This can mean"),
        "{}",
        broad[0].2
    );
    assert_eq!(found(&modules(16))[0].1, Severity::High);
}

#[test]
fn the_import_and_god_class_options_move_their_bars() {
    let defaults = CoherenceOptions::default();
    let modules: String = (0..6)
        .map(|index| format!("import pkg.part{index}\n"))
        .collect();

    assert!(severities_with("module.py", defaults, &modules).is_empty());
    let narrow = CoherenceOptions {
        import_breadth_threshold: 5,
        high_import_breadth_threshold: 5,
        ..defaults
    };
    assert_eq!(
        severities_with("module.py", narrow, &modules),
        [Severity::High]
    );

    let class = class_with_methods(6, "");
    assert!(severities_with("module.py", defaults, &class).is_empty());
    let strict = |medium, high| CoherenceOptions {
        god_class_method_count_medium: medium,
        god_class_method_count_high: high,
        ..defaults
    };
    assert_eq!(
        severities_with("module.py", strict(5, 6), &class),
        [Severity::Medium]
    );
    assert_eq!(
        severities_with("module.py", strict(5, 5), &class),
        [Severity::High]
    );
}

#[test]
fn a_test_file_is_judged_on_its_imports_only() {
    let source = format!(
        "from a import *\n\nclass Invoice:\n    pass\n\nclass Parser:\n    pass\n\n{}",
        functions(&UNRELATED)
    );
    let messages: Vec<String> = found_in(SourceFile {
        name: "tests/test_module.py",
        text: &source,
    })
    .into_iter()
    .map(|(_, _, message)| message)
    .collect();

    assert_eq!(messages.len(), 1);
    assert!(messages[0].starts_with("Import scope pollution"));
    assert_eq!(found(&source).len(), 3);
}

#[test]
fn a_package_facade_re_exports_without_importing() {
    let names = numbered("Name", 12);
    let facade = format!(
        "from .api import {}\n__all__ = [{}]\n",
        names.join(", "),
        names
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );

    assert!(
        found_in(SourceFile {
            name: "pkg/__init__.py",
            text: &facade
        })
        .is_empty()
    );
    assert_eq!(
        found_in(SourceFile {
            name: "pkg/module.py",
            text: &facade
        })
        .len(),
        1
    );
}

/// A local lambda bound to a variable is a function of its own for the detectors that read
/// `is_function_definition`, and a detail of its function for coherence, which reads the role.
#[cfg(all_languages)]
#[test]
fn a_local_bound_lambda_is_a_definition_but_no_free_function_of_the_file() {
    use esa_grammars::{Grammar, ParsedSource};

    use super::collection::collect;
    use crate::analyze::Document;
    use crate::detectors::callables::function_definitions;
    use crate::languages::adapter_for;

    let cases = [
        (
            Grammar::Cpp,
            "void outer() {\n    auto keep = [](int a, int b) { return a; };\n    keep(1, 2);\n}\n",
        ),
        (
            Grammar::Kotlin,
            "fun outer() {\n    val keep = { a: Int, b: Int -> a }\n    keep(1, 2)\n}\n",
        ),
        (
            Grammar::Rust,
            "fn outer() {\n    let keep = |a: i32, b: i32| a;\n    keep(1, 2);\n}\n",
        ),
        (
            Grammar::TypeScript,
            "function outer() {\n  const keep = (a: number, b: number) => a;\n  keep(1, 2);\n}\n",
        ),
        (
            Grammar::CSharp,
            "class C {\n    void Outer() {\n        System.Func<int, int, int> keep = (int a, int b) => a;\n        keep(1, 2);\n    }\n}\n",
        ),
    ];
    let options = Options::default();
    for (grammar, source) in cases {
        let parsed = ParsedSource::parse(grammar, source).unwrap();
        let document = Document {
            file_name: "module",
            source,
            parsed: &parsed,
            language: adapter_for(grammar),
            options: &options,
        };
        let definitions = function_definitions(&document).len();
        let collected = collect(&document);
        let counted = collected.free_functions.len()
            + collected
                .classes
                .iter()
                .map(|class| class.methods.len())
                .sum::<usize>();
        assert_eq!(definitions, 2, "{grammar:?}: the method and the lambda");
        assert_eq!(counted, 1, "{grammar:?}: only the method is the file's own");
    }
}
