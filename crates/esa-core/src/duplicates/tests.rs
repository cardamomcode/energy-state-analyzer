//! Tests of the whole path: files in, groups and differences out.

use esa_grammars::Grammar;

use super::{FileFragments, Group, Settings, differences, fragments, groups, names_in};
use crate::analyze::SourceFile;

const SMALL: Settings = Settings {
    min_tokens: 8,
    min_copies: 2,
    include_test_files: false,
};

/// The fragments of some files of one language, named `a`, `b`, `c`, and so on in their order.
fn compared(grammar: Grammar, texts: &[&str]) -> Vec<FileFragments> {
    let suffix = match grammar {
        Grammar::FSharp => "fs",
        Grammar::Rust => "rs",
        _ => "py",
    };
    texts
        .iter()
        .zip('a'..='z')
        .map(|(text, letter)| {
            let name = format!("{letter}.{suffix}");
            let file = SourceFile { name: &name, text };
            FileFragments {
                file: name.clone(),
                grammar,
                fragments: fragments(file, grammar, &SMALL).unwrap(),
            }
        })
        .collect()
}

fn python(texts: &[&str]) -> Vec<FileFragments> {
    compared(Grammar::Python, texts)
}

fn lines(groups: &[Group]) -> Vec<Vec<(String, usize, usize)>> {
    groups
        .iter()
        .map(|group| {
            group
                .copies
                .iter()
                .map(|copy| (copy.file.clone(), copy.lines.0, copy.lines.1))
                .collect()
        })
        .collect()
}

#[test]
fn copies_that_differ_only_in_names_and_literals_are_one_group() {
    let a = "def f(x):\n    if x > 1:\n        return x + 1\n    return 0\n";
    let b = "def g(y):\n    if y > 5:\n        return y + 5\n    return 2\n";

    let found = groups(&python(&[a, b]), &SMALL);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 1, 4), ("b.py".to_owned(), 1, 4)]]
    );
}

#[test]
fn a_name_used_twice_does_not_match_two_names() {
    let a = "def f(x, y):\n    return x + x + x + x + x\n";
    let b = "def g(x, y):\n    return x + y + x + x + x\n";

    assert_eq!(groups(&python(&[a, b]), &SMALL), []);
}

#[test]
fn a_different_operator_is_a_different_shape() {
    let a = "def f(x, y):\n    return x + y + x + y\n";
    let b = "def f(x, y):\n    return x - y + x + y\n";

    assert_eq!(groups(&python(&[a, b]), &SMALL), []);
}

#[test]
fn comments_do_not_hide_a_copy() {
    let a = "def f(x):\n    return x + 1 + x + 1\n";
    let b = "def f(x):\n    # why\n    return x + 1 + x + 1  # note\n";

    assert_eq!(groups(&python(&[a, b]), &SMALL).len(), 1);
}

#[test]
fn only_the_largest_copy_is_reported() {
    let text = "def f(x):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return 0\n";
    let found = groups(&python(&[text, text]), &SMALL);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 1, 4), ("b.py".to_owned(), 1, 4)]]
    );
}

#[test]
fn a_piece_that_occurs_twice_outside_the_larger_copies_is_reported_too() {
    let function = "def f(x):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return 0\n";
    let alone = "if y > 3:\n    return y + 3 + y + 3 + y\n";

    let once = python(&[function, function, alone]);
    let twice = python(&[function, function, alone, alone]);

    assert_eq!(groups(&once, &SMALL).len(), 1);
    let found = groups(&twice, &SMALL);
    let copies: Vec<usize> = found.iter().map(|group| group.copies.len()).collect();
    assert_eq!(copies, [4, 2]);
}

#[test]
fn a_string_is_one_name_whatever_it_holds() {
    let fsharp = |texts: &[&str]| compared(Grammar::FSharp, texts);
    let a = "let f x =\n    call (x, \"add\", \"add\", x)\n";
    let b = "let f x =\n    call (x, \"a longer\\ttext\", \"a longer\\ttext\", x)\n";
    let c = "let f x =\n    call (x, \"add\", \"other\", x)\n";

    assert_eq!(groups(&fsharp(&[a, b]), &SMALL).len(), 1);
    assert_eq!(groups(&fsharp(&[a, c]), &SMALL), []);
}

#[test]
fn imports_and_test_scopes_are_no_part_of_a_copy() {
    let imports = "use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};\n";
    let tests =
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert_eq!(1 + 1 + 1 + 1, 4); }\n}\n";
    let text = format!("{imports}{tests}");

    let files = compared(Grammar::Rust, &[&text, &text]);

    assert_eq!(groups(&files, &SMALL), []);
}

#[test]
fn fewer_copies_than_asked_for_are_no_group() {
    let text = "def f(x):\n    return x + 1 + x + 1\n";
    let three = Settings {
        min_copies: 3,
        ..SMALL
    };

    assert_eq!(groups(&python(&[text, text]), &three), []);
}

#[test]
fn a_test_file_is_compared_only_when_asked() {
    let file = SourceFile {
        name: "tests/a.py",
        text: "def f(x):\n    return x + 1 + x + 1\n",
    };
    let included = Settings {
        include_test_files: true,
        ..SMALL
    };

    assert_eq!(fragments(file, Grammar::Python, &SMALL).unwrap(), []);
    assert!(
        !fragments(file, Grammar::Python, &included)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_differences_are_the_names_the_copies_disagree_on() {
    let a = "def f(x):\n    return load(x) + 1\n";
    let b = "def f(x):\n    return read(x) + 1\n";
    let names: Vec<Vec<String>> = [a, b]
        .iter()
        .map(|text| {
            let file = SourceFile { name: "a.py", text };
            let whole = 0..text.encode_utf16().count();
            names_in(file, Grammar::Python, &SMALL, &[whole])
                .unwrap()
                .remove(0)
                .names
        })
        .collect();

    assert_eq!(
        differences(&names),
        [["load".to_owned(), "read".to_owned()]]
    );
}
