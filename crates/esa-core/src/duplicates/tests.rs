//! Tests of the whole path: files in, groups and differences out.

use esa_grammars::Grammar;

use super::{FileFragments, Group, Occurrence, Settings, Shape, Source, fragments, groups};
use crate::analyze::{AnalysisError, SourceFile};

const SMALL: Settings = Settings {
    min_tokens: 8,
    min_copies: 2,
    include_test_files: false,
};

/// The suffix of a test file in a grammar.
fn suffix(grammar: Grammar) -> &'static str {
    match grammar {
        Grammar::FSharp => "fs",
        Grammar::Rust => "rs",
        Grammar::TypeScript => "ts",
        Grammar::Cpp => "hpp",
        Grammar::CSharp => "cs",
        Grammar::Kotlin => "kt",
        _ => "py",
    }
}

/// The groups among some files of one language, named `a`, `b`, `c`, and so on in their order.
fn grouped(grammar: Grammar, texts: &[&str], settings: &Settings) -> Vec<Group> {
    grouped_in_rounds(grammar, texts, settings).0
}

/// The groups among some files, and how many rounds they were settled in.
fn grouped_in_rounds(grammar: Grammar, texts: &[&str], settings: &Settings) -> (Vec<Group>, usize) {
    let named: Vec<(String, &str)> = ('a'..='z')
        .map(|letter| format!("{letter}.{}", suffix(grammar)))
        .zip(texts.iter().copied())
        .collect();
    let files: Vec<FileFragments> = named
        .iter()
        .map(|(name, text)| FileFragments {
            file: name.clone(),
            grammar,
            fragments: fragments(SourceFile { name, text }, grammar, settings).unwrap(),
        })
        .collect();
    let mut rounds = 0;
    let patterns = |wanted: &[Occurrence]| -> Result<Vec<Option<Shape>>, AnalysisError> {
        rounds += 1;
        wanted
            .iter()
            .map(|copy| {
                let (name, text) = named.iter().find(|(name, _)| *name == copy.file).unwrap();
                let file = SourceFile { name, text };
                let source = Source::read(file, grammar, settings)?;
                let found = source.patterns(std::slice::from_ref(&copy.span));
                Ok(found.first().map(|piece| piece.value))
            })
            .collect()
    };
    let found = groups(&files, settings, patterns).unwrap();
    (found, rounds)
}

#[cfg(feature = "python")]
fn python(texts: &[&str]) -> Vec<Group> {
    grouped(Grammar::Python, texts, &SMALL)
}

#[cfg(any(feature = "fsharp", feature = "python", feature = "rust"))]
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

#[cfg(feature = "python")]
#[test]
fn copies_that_differ_only_in_names_and_literals_are_one_group() {
    let a = "def f(x):\n    if x > 1:\n        return x + 1\n    return 0\n";
    let b = "def g(y):\n    if y > 5:\n        return y + 5\n    return 2\n";

    let found = python(&[a, b]);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 2, 4), ("b.py".to_owned(), 2, 4)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_name_used_twice_does_not_match_two_names() {
    let a = "def f(x, y):\n    return x + x + x + x + x\n";
    let b = "def g(x, y):\n    return x + y + x + x + x\n";

    assert_eq!(python(&[a, b]), []);
}

#[cfg(feature = "python")]
#[test]
fn a_different_operator_is_a_different_shape() {
    let a = "def f(x, y):\n    return x + y + x + y\n";
    let b = "def f(x, y):\n    return x - y + x + y\n";

    assert_eq!(python(&[a, b]), []);
}

#[cfg(feature = "python")]
#[test]
fn comments_do_not_hide_a_copy() {
    let a = "def f(x):\n    return x + 1 + x + 1\n";
    let b = "def f(x):\n    # why\n    return x + 1 + x + 1  # note\n";

    assert_eq!(python(&[a, b]).len(), 1);
}

#[cfg(feature = "python")]
#[test]
fn only_the_largest_copy_is_reported() {
    let text = "def f(x):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return 0\n";
    let found = python(&[text, text]);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 2, 4), ("b.py".to_owned(), 2, 4)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_piece_that_occurs_twice_outside_the_larger_copies_is_reported_too() {
    let function = "def f(x):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return 0\n";
    let alone = "if y > 3:\n    return y + 3 + y + 3 + y\n";

    assert_eq!(python(&[function, function, alone]).len(), 1);
    let found = python(&[function, function, alone, alone]);
    let copies: Vec<usize> = found.iter().map(|group| group.copies.len()).collect();
    assert_eq!(copies, [4, 2]);
}

#[cfg(feature = "python")]
#[test]
fn copies_inside_pieces_that_only_share_an_outline_are_found() {
    let a = "def f(x, y):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return y\n";
    let b = "def f(x, y):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return x\n";

    assert_eq!(
        lines(&python(&[a, b])),
        [[("a.py".to_owned(), 2, 3), ("b.py".to_owned(), 2, 3)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_piece_inside_a_group_that_is_left_out_is_not_hidden_by_it() {
    let function = "def f(x, y):\n    if x > 1:\n        return x + 1 + x + 1 + x\n    return y\n";
    let branch = "if x > 1:\n    return x + 1 + x + 1 + x\n";
    let statement = "return x + 1 + x + 1 + x\n";

    let found = python(&[function, function, branch, statement]);

    // The branch has one copy outside the function, so it is left out, and only the body of the
    // function covers the statement: its copies in `c` and `d` are shown nowhere else.
    assert_eq!(
        lines(&found),
        [
            vec![
                ("a.py".to_owned(), 3, 3),
                ("b.py".to_owned(), 3, 3),
                ("c.py".to_owned(), 2, 2),
                ("d.py".to_owned(), 1, 1),
            ],
            vec![("a.py".to_owned(), 2, 4), ("b.py".to_owned(), 2, 4)],
        ]
    );
}

#[cfg(feature = "fsharp")]
#[test]
fn a_string_is_one_name_whatever_it_holds() {
    let fsharp = |texts: &[&str]| grouped(Grammar::FSharp, texts, &SMALL);
    let a = "let f x =\n    call (x, \"add\", \"add\", x)\n";
    let b = "let f x =\n    call (x, \"a longer\\ttext\", \"a longer\\ttext\", x)\n";
    let c = "let f x =\n    call (x, \"add\", \"other\", x)\n";

    assert_eq!(fsharp(&[a, b]).len(), 1);
    assert_eq!(fsharp(&[a, c]), []);
}

#[cfg(feature = "rust")]
#[test]
fn imports_and_test_scopes_are_no_part_of_a_copy() {
    let imports = "use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};\n";
    let tests =
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert_eq!(1 + 1 + 1 + 1, 4); }\n}\n";
    let text = format!("{imports}{tests}");

    assert_eq!(grouped(Grammar::Rust, &[&text, &text], &SMALL), []);
}

#[cfg(feature = "python")]
#[test]
fn fewer_copies_than_asked_for_are_no_group() {
    let text = "def f(x):\n    return x + 1 + x + 1\n";
    let three = Settings {
        min_copies: 3,
        ..SMALL
    };

    assert_eq!(grouped(Grammar::Python, &[text, text], &three), []);
}

#[cfg(feature = "python")]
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

    let left_out = fragments(file, Grammar::Python, &SMALL).unwrap();
    assert!(left_out.nodes.is_empty() && left_out.lists.is_empty());
    assert!(
        !fragments(file, Grammar::Python, &included)
            .unwrap()
            .nodes
            .is_empty()
    );
}

#[cfg(feature = "python")]
#[test]
fn the_differences_are_the_names_the_copies_disagree_on() {
    let a = "def f(x):\n    return load(x) + 1\n";
    let b = "def f(x):\n    return read(x) + 1\n";
    let names: Vec<Vec<String>> = [a, b]
        .iter()
        .map(|text| {
            let file = SourceFile { name: "a.py", text };
            let whole = 0..text.encode_utf16().count();
            Source::read(file, Grammar::Python, &SMALL)
                .unwrap()
                .names(&[whole])
                .remove(0)
                .value
        })
        .collect();

    assert_eq!(
        super::differences(&names),
        [["load".to_owned(), "read".to_owned()]]
    );
}

/// An implementation that returns its type's one field, under a header such as `impl A`.
#[cfg(feature = "rust")]
fn rust_impl(header: &str) -> String {
    format!(
        "{header} {{\n    fn value(&self, scale: u8, offset: u8) -> u8 {{\n        self.0\n    }}\n}}\n"
    )
}

#[cfg(feature = "rust")]
#[test]
fn what_a_trait_dictates_is_no_copy() {
    let of_trait = [
        rust_impl("impl Scaled for A"),
        rust_impl("impl Scaled for B"),
    ];
    let inherent = [rust_impl("impl A"), rust_impl("impl B")];

    let dictated = grouped(Grammar::Rust, &[&of_trait[0], &of_trait[1]], &SMALL);
    let chosen = grouped(Grammar::Rust, &[&inherent[0], &inherent[1]], &SMALL);

    assert_eq!(lines(&dictated), Vec::<Vec<(String, usize, usize)>>::new());
    assert_eq!(
        lines(&chosen),
        [[("a.rs".to_owned(), 1, 5), ("b.rs".to_owned(), 1, 5)]]
    );
}

#[cfg(feature = "rust")]
#[test]
fn the_body_of_a_method_a_trait_asks_for_is_still_compared() {
    let text = "impl Scaled for A {\n    fn value(&self, scale: u8) -> u8 {\n        let scaled = self.0 * scale + self.0;\n        scaled * scaled\n    }\n}\n";
    let other = text.replace("for A", "for B");

    let found = grouped(Grammar::Rust, &[text, &other], &SMALL);

    assert_eq!(
        lines(&found),
        [[("a.rs".to_owned(), 2, 5), ("b.rs".to_owned(), 2, 5)]]
    );
}

/// Settings under which no single statement of the run tests is large enough to be a piece.
#[cfg(feature = "python")]
const RUNS: Settings = Settings {
    min_tokens: 12,
    min_copies: 2,
    include_test_files: false,
};

#[cfg(feature = "python")]
#[test]
fn a_run_of_statements_inside_functions_that_differ_is_a_copy() {
    let a = "def f(r):\n    start(r)\n    u = auth(r)\n    check(u)\n    audit(u, r)\n    return make(u)\n";
    let b = "def g(q, k):\n    i = load(k)\n    w = auth(q)\n    check(w)\n    audit(w, q)\n    i.apply(q)\n    return i\n";

    let found = grouped(Grammar::Python, &[a, b], &RUNS);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 3, 5), ("b.py".to_owned(), 3, 5)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_run_whose_names_repeat_in_another_way_is_no_copy() {
    let a = "def f(r):\n    start(r)\n    u = auth(r)\n    check(u)\n    audit(u, r)\n    return make(u)\n";
    let b = "def g(q, k):\n    i = load(k)\n    w = auth(q)\n    check(q)\n    audit(w, q)\n    i.apply(q)\n    return i\n";

    assert_eq!(grouped(Grammar::Python, &[a, b], &RUNS), []);
}

#[cfg(feature = "python")]
#[test]
fn runs_that_share_only_some_statements_are_both_reported() {
    let middle =
        "    u = auth(r)\n    check(u)\n    audit(u, r)\n    v = seal(u)\n    store(v, r)\n";
    let a = format!("def f(r):\n    start(r)\n{middle}    finish(r)\n");
    let head = "def g(r):\n    u = auth(r)\n    check(u)\n    audit(u, r)\n    return 2\n";
    let tail = "def h(u, r):\n    audit(u, r)\n    v = seal(u)\n    store(v, r)\n    return v\n";

    let found = grouped(Grammar::Python, &[&a, head, tail], &RUNS);

    assert_eq!(
        lines(&found),
        [
            [("a.py".to_owned(), 5, 7), ("c.py".to_owned(), 2, 4)],
            [("a.py".to_owned(), 3, 5), ("b.py".to_owned(), 2, 4)],
        ]
    );
}

#[cfg(feature = "python")]
#[test]
fn the_copies_of_a_run_share_no_statement() {
    let text =
        "def f(a):\n    add(a, 1)\n    add(a, 1)\n    add(a, 1)\n    add(a, 1)\n    return a\n";

    let found = grouped(Grammar::Python, &[text], &RUNS);

    // Two runs of two, and not the three that start at each of the first three statements.
    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 2, 3), ("a.py".to_owned(), 4, 5)]]
    );
}

#[cfg(feature = "fsharp")]
#[test]
fn a_run_in_a_chain_is_found_wherever_it_is_in_the_chain() {
    let a = "let f r =\n    start r\n    let u = auth r\n    check u\n    audit u r\n    make u\n";
    let b = "let g q k =\n    let w = auth q\n    check w\n    audit w q\n    let i = load k\n    apply i q\n";

    let found = grouped(Grammar::FSharp, &[a, b], &SMALL);

    assert_eq!(
        lines(&found),
        [[("a.fs".to_owned(), 3, 5), ("b.fs".to_owned(), 2, 4)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_signature_is_no_copy_and_a_body_is() {
    let header = "def handle(compiler, context, range, kind, info, receiver, arguments):\n";
    let a = format!("{header}    return compiler.call(info, arguments)\n");
    let b = format!("{header}    kind.check(range)\n    context.note(receiver)\n");
    let same_work = "def f(x):\n    return x.left.call(x.right, x.right)\n";
    let again = "def g(y, z):\n    return y.left.call(y.right, y.right)\n";

    assert_eq!(python(&[&a, &b]), []);
    assert_eq!(
        lines(&python(&[same_work, again])),
        [[("a.py".to_owned(), 2, 2), ("b.py".to_owned(), 2, 2)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_function_written_twice_is_found_by_its_body() {
    let text = "def handle(compiler, info):\n    return compiler.call(info, info)\n";

    assert_eq!(
        lines(&python(&[text, text])),
        [[("a.py".to_owned(), 2, 2), ("b.py".to_owned(), 2, 2)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_function_is_as_large_as_its_body_however_long_its_signature() {
    let wrapper = |name: &str| {
        format!(
            "def {name}[T](source: Block[T], count: int, start: int) -> Block[T]:\n    \
             return source.{name}(count)\n"
        )
    };
    let texts = [wrapper("take"), wrapper("skip"), wrapper("take_last")];
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();

    // Each wrapper holds more than thirty tokens, seven of them in its body.
    assert_eq!(grouped(Grammar::Python, &texts, &Settings::default()), []);
    assert_eq!(python(&texts), []);
}

#[cfg(feature = "python")]
#[test]
fn a_documentation_string_is_no_token_and_no_difference() {
    let a = "def f(x):\n    \"\"\"Add one, twice.\"\"\"\n    return x + 1 + x + 1\n";
    let b = "def f(x):\n    return x + 1 + x + 1\n";
    let file = |text| SourceFile { name: "a.py", text };

    let found = python(&[a, b]);

    assert_eq!(
        lines(&found),
        [[("a.py".to_owned(), 3, 3), ("b.py".to_owned(), 2, 2)]]
    );
    let documented = fragments(file(a), Grammar::Python, &SMALL).unwrap();
    let bare = fragments(file(b), Grammar::Python, &SMALL).unwrap();
    assert_eq!(
        documented.nodes.iter().map(|piece| piece.tokens).max(),
        bare.nodes.iter().map(|piece| piece.tokens).max()
    );
}

#[cfg(feature = "fsharp")]
#[test]
fn a_signature_is_no_copy_where_a_callable_is_measured_whole() {
    let header = "(com: Compiler) (ctx: Context) (info: CallInfo) (args: Expr list) =";
    let a = format!("let first {header}\n    com.call info\n\nlet other x = x\n");
    let b = format!("let second {header}\n    ctx.note args\n    args\n");

    assert_eq!(grouped(Grammar::FSharp, &[&a, &b], &SMALL), []);
}

/// Whether three files that share only the declaration `signature`, each with other
/// declarations around it, hold a copy.
#[cfg(any(
    feature = "cpp",
    feature = "csharp",
    feature = "kotlin",
    feature = "rust",
    feature = "typescript"
))]
fn shares_a_signature(grammar: Grammar, around: [(&str, &str); 3], signature: &str) -> bool {
    let texts = around.map(|(before, after)| format!("{before}{signature}\n{after}"));
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    !grouped(grammar, &texts, &SMALL).is_empty()
}

#[cfg(feature = "rust")]
#[test]
fn a_function_a_trait_declares_is_no_copy() {
    let around = [
        ("trait A {\n    fn one(&self) -> u8;\n", "}\n"),
        (
            "trait B {\n",
            "    fn two(&mut self, x: u8);\n    fn three();\n}\n",
        ),
        ("trait C {\n    const N: u8;\n", "}\n"),
    ];
    let signature =
        "fn handle(&self, compiler: &Compiler, context: &mut Context, kind: Kind) -> Outcome;";

    assert!(!shares_a_signature(Grammar::Rust, around, signature));
}

#[cfg(feature = "typescript")]
#[test]
fn a_method_of_an_interface_an_abstract_method_and_an_ambient_function_are_no_copies() {
    let around = [
        ("interface A {\n    one(): number;\n", "}\n"),
        ("abstract class B {\n    abstract ", "    q: number;\n}\n"),
        ("declare function ", "let z = [1, 2];\n"),
    ];
    let signature = "handle(compiler: Compiler, context: Context, kind: Kind): Outcome;";

    assert!(!shares_a_signature(Grammar::TypeScript, around, signature));
}

#[cfg(feature = "cpp")]
#[test]
fn a_prototype_and_a_member_function_declared_in_a_class_are_no_copies() {
    let around = [
        ("struct A {\n    int one();\n", "};\n"),
        ("class B {\n    virtual ", "    int q;\n};\n"),
        ("", "extern int z;\nvoid f(int);\n"),
    ];
    let signature = "Outcome* handle(Compiler& compiler, Context& context, Kind kind);";

    assert!(!shares_a_signature(Grammar::Cpp, around, signature));
}

#[cfg(feature = "csharp")]
#[test]
fn a_method_of_an_interface_an_abstract_method_and_a_delegate_are_no_copies() {
    let around = [
        ("interface A {\n    int One();\n", "}\n"),
        (
            "abstract class B {\n    public abstract ",
            "    int q;\n}\n",
        ),
        ("delegate ", ""),
    ];
    let signature = "Outcome Handle(Compiler compiler, Context context, Kind kind);";

    assert!(!shares_a_signature(Grammar::CSharp, around, signature));
}

#[cfg(feature = "kotlin")]
#[test]
fn a_function_of_an_interface_and_an_abstract_or_external_function_are_no_copies() {
    let around = [
        ("interface A {\n    fun one(): Int\n", "}\n"),
        (
            "abstract class B {\n    abstract ",
            "    val q: Int = 1\n}\n",
        ),
        ("external ", "val z = 1\n"),
    ];
    let signature = "fun handle(compiler: Compiler, context: Context, kind: Kind): Outcome";

    assert!(!shares_a_signature(Grammar::Kotlin, around, signature));
}

#[cfg(feature = "kotlin")]
#[test]
fn a_signature_is_no_copy_where_the_grammar_gives_a_body_no_field() {
    let header = "(compiler: Compiler, context: Context, kind: Kind, info: Info): Outcome";
    let a = format!("fun first{header} {{\n    return compiler.run(info)\n}}\n");
    let b = format!("fun second{header} {{\n    context.note(kind)\n    return info.first()\n}}\n");
    let c = format!("fun third{header} = kind\n");

    assert_eq!(grouped(Grammar::Kotlin, &[&a, &b, &c], &SMALL), []);
}

#[cfg(feature = "typescript")]
#[test]
fn the_signature_of_a_callable_that_is_the_body_of_another_is_no_copy() {
    let header = "(x: number) => (compiler: Compiler, context: Context, kind: Kind, info: Info) =>";
    let a = format!("export const a = {header} {{ return x + 1; }};\n");
    let b = format!("export const b = {header} {{ return compiler.run(info); }};\n");
    let c = format!("export const c = {header} {{ context.note(kind); return 1; }};\n");

    assert_eq!(grouped(Grammar::TypeScript, &[&a, &b, &c], &SMALL), []);
}

/// A function of one statement written `count` times, each `rows` a row of the table.
#[cfg(feature = "python")]
fn table(rows: &[&str], count: usize) -> String {
    let body: String = rows.iter().map(|row| format!("    {row}\n")).collect();
    format!("def f(a):\n{}    return a\n", body.repeat(count))
}

#[cfg(feature = "python")]
#[test]
fn a_statement_written_many_times_is_one_group() {
    let found = grouped(Grammar::Python, &[&table(&["add(a, 1)"], 31)], &RUNS);

    // Fifteen pairs, and not also the runs of three, four, and more that fit twice.
    let copies: Vec<usize> = found.iter().map(|group| group.copies.len()).collect();
    assert_eq!(copies, [15]);
    assert_eq!(found[0].copies[0].lines, (2, 3));
    assert_eq!(found[0].copies[14].lines, (30, 31));
}

#[cfg(feature = "python")]
#[test]
fn rows_of_several_statements_written_many_times_are_one_group() {
    let found = grouped(
        Grammar::Python,
        &[&table(&["b = get(a)", "put(a, b, 1)"], 10)],
        &RUNS,
    );

    // The rows, and not the same statements read from the second of each row.
    let copies: Vec<usize> = found.iter().map(|group| group.copies.len()).collect();
    assert_eq!(copies, [10]);
    assert_eq!(found[0].copies[0].lines, (2, 3));
}

#[cfg(feature = "python")]
#[test]
fn a_large_statement_written_many_times_is_listed_as_the_statement() {
    let found = python(&[&table(&["add(a, 1, a, 2, a, 3)"], 9)]);

    let copies: Vec<usize> = found.iter().map(|group| group.copies.len()).collect();
    assert_eq!(copies, [9]);
}

/// A function that is one chain of `links` branches, each inside the one before, and ends in
/// `last`.
#[cfg(feature = "typescript")]
fn chain(links: usize, last: &str) -> String {
    let arms: String = (0..links)
        .map(|link| format!("    if (kind === {link}) {{ return compute(a, b, {link}); }} else\n"))
        .collect();
    format!("function handle(kind: number, a: number, b: number) {{\n{arms}    {{ {last} }}\n}}\n")
}

#[cfg(feature = "typescript")]
#[test]
fn pieces_inside_each_other_that_share_only_an_outline_are_settled_in_few_rounds() {
    const LINKS: usize = 48;
    let texts = [
        chain(LINKS, "return compute(a, b, a);"),
        chain(LINKS, "return compute(a, b, b);"),
        chain(LINKS, "return compute(kind, a, b);"),
    ];
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();

    let (found, rounds) = grouped_in_rounds(Grammar::TypeScript, &texts, &Settings::default());

    // Every link ends in the last branch, where the three files use their names differently,
    // so no link is a copy, and each is asked about. One in a round would be `LINKS` rounds.
    assert_eq!(found, []);
    assert!(rounds < LINKS / 4, "{rounds} rounds");
}

#[cfg(feature = "python")]
#[test]
fn a_piece_asked_about_early_is_reported_as_when_it_is_asked_in_turn() {
    // The first two branches differ in how they use their names, and the third is a copy:
    // it waits for both, and is found whether or not it is asked about before they are.
    let nested = |[first, second]: [&str; 2]| {
        format!(
            "def f(x, y):\n    if x > 1:\n        {first}\n        if y > 2:\n            {second}\n            if x > y:\n                return x + y + x + y + x\n"
        )
    };
    let a = nested(["use(x, x)", "use(y, y)"]);
    let b = nested(["use(x, y)", "use(y, x)"]);

    assert_eq!(
        lines(&python(&[&a, &b])),
        [[("a.py".to_owned(), 6, 7), ("b.py".to_owned(), 6, 7)]]
    );
}

#[cfg(feature = "python")]
#[test]
fn a_piece_without_a_name_is_still_a_piece() {
    let text = "def f():\n    return [[], [], [], [], []]\n";
    let list = text.find('[').unwrap()..text.rfind(']').unwrap() + 1;
    let source = Source::read(SourceFile { name: "a.py", text }, Grammar::Python, &SMALL).unwrap();

    let pieces = source.patterns(&[list.clone(), 0..1]);

    // The list is a piece, and the first character of the file is none.
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].span, list);
}

/// A Python body of 34 tokens under a header.
#[cfg(feature = "python")]
fn python_function(header: &str) -> String {
    format!(
        "{header}\n    total = len(rows) + limit\n    for row in rows:\n        \
         if row > limit:\n            total = total + row * 2\n        else:\n            \
         total = total - row\n    return total\n"
    )
}

/// The tokens of the one group among three copies of a text.
#[cfg(any(
    feature = "cpp",
    feature = "csharp",
    feature = "python",
    feature = "typescript"
))]
fn tokens_of_three(grammar: Grammar, text: &str) -> Vec<usize> {
    let three = Settings {
        min_tokens: 5,
        min_copies: 3,
        include_test_files: false,
    };
    grouped(grammar, &[text, text, text], &three)
        .iter()
        .map(|group| group.tokens)
        .collect()
}

#[cfg(feature = "python")]
#[test]
fn a_default_value_is_a_part_of_the_signature() {
    let plain = python_function("def f(rows, limit, other):");
    let defaults = python_function("def f(rows, limit=0, other=\"none\"):");

    assert_eq!(
        tokens_of_three(Grammar::Python, &defaults),
        tokens_of_three(Grammar::Python, &plain)
    );
}

#[cfg(feature = "typescript")]
#[test]
fn a_type_keyword_that_reads_like_a_literal_is_a_part_of_the_signature() {
    let function = |types: [&str; 2]| {
        format!(
            "function f(rows: {}[], limit: {}, name: {}): {} {{\n  let total = rows.length + limit;\n  \
             for (const row of rows) {{\n    total = total + row * 2 - limit;\n  }}\n  \
             return total;\n}}\n",
            types[0], types[0], types[1], types[0]
        )
    };

    assert_eq!(
        tokens_of_three(Grammar::TypeScript, &function(["number", "string"])),
        tokens_of_three(Grammar::TypeScript, &function(["Count", "boolean"]))
    );
}

#[cfg(feature = "cpp")]
#[test]
fn the_member_initializers_of_a_constructor_are_its_work() {
    let text = "class A {\npublic:\n  A(int rows, int limit) : first(rows + limit), \
                second(rows * limit), third(rows - limit) {}\n  int first;\n};\n";
    let without = "class A {\npublic:\n  A(int rows, int limit) {}\n  int first;\n};\n";

    let with_list = tokens_of_three(Grammar::Cpp, text);
    let bare = tokens_of_three(Grammar::Cpp, without);

    // Three initializers of six tokens each, the colon, and the commas between them.
    assert_eq!(with_list.len(), 1);
    assert_eq!(bare.len(), 1);
    assert_eq!(with_list[0] - bare[0], 21);
}

#[cfg(feature = "csharp")]
#[test]
fn the_call_of_a_base_constructor_is_the_work_of_a_constructor() {
    let text = "class A : Base {\n  public A(int rows, int limit) : base(rows + limit, \
                rows * limit) { }\n}\n";
    let without = "class A : Base {\n  public A(int rows, int limit) { }\n}\n";

    let with_call = tokens_of_three(Grammar::CSharp, text);
    let bare = tokens_of_three(Grammar::CSharp, without);

    // `: base ( rows + limit , rows * limit )`.
    assert_eq!(with_call.len(), 1);
    assert_eq!(bare.len(), 1);
    assert_eq!(with_call[0] - bare[0], 11);
}

#[cfg(feature = "python")]
#[test]
fn a_string_that_holds_code_is_a_statement_and_no_documentation() {
    let logged = python_function("def f(rows, limit):\n    f\"{launch(rows)} {send(limit)}\"");
    let documented = python_function("def f(rows, limit):\n    \"\"\"Add the rows up.\"\"\"");
    let bare = python_function("def f(rows, limit):");
    let three = Settings {
        min_tokens: 30,
        min_copies: 3,
        include_test_files: false,
    };
    let copies_of = |texts: &[&str]| -> Vec<usize> {
        grouped(Grammar::Python, texts, &three)
            .iter()
            .map(|group| group.copies.len())
            .collect()
    };

    assert_eq!(copies_of(&[&logged, &logged, &logged, &bare]), [3]);
    assert_eq!(
        copies_of(&[&documented, &documented, &documented, &bare]),
        [4]
    );
}
