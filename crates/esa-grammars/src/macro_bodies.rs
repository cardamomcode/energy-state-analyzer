//! # Macro bodies
//!
//! Makes the code inside Rust macro invocations readable. The grammar gives a macro's arguments
//! as raw tokens, so an `if` in `result! { … }` or a closure in `assert!(…)` is no branch and no
//! function to a detector. Nothing is expanded: the text of an invocation is rewritten, unit for
//! unit, into an ordinary Rust expression, and the caller parses the result.
//!
//! An invocation loses its name and keeps its delimiters, which are Rust on their own: `{ … }`
//! is a block, `( … )` a tuple or a parenthesized expression, and `[ … ]` an array. Among the
//! items of a module or an `impl`, as in `cfg_unix! { fn … }`, it loses its braces too, so that
//! the items in it are items of that module or `impl`.
//!
//! In braces, the keywords of F#-style computation expressions (the `letbang` crate, and builders like it)
//! become the plain keywords they stand for:
//!
//! | Written | Read as |
//! |---|---|
//! | `let!`, `for!`, `while!`, `match!`, `return!`, `yield!` | the keyword without its `!` |
//! | `and!` | `let` |
//! | `do!` | nothing: the step is a statement |
//! | `try! { … } with error => { … }` | `try { … }; { … }` |
//! | a leading `-> Result<_, Error>;` | nothing |
//!
//! Reading path: `open_bodies` (each invocation, and those inside it) → `place_of` and
//! `readable_body` (which have a body to read, and as what) → `opening_of` (the text to read
//! instead) → `BodyText` (the table above) → `apply_readable` (which of those texts the code
//! around them can hold).

use std::ops::Range;

use tree_sitter::{Node, Parser, Tree};

use crate::kinds::NodeKind;
use crate::source::span_of;

const EXPRESSION_STATEMENT: &str = "expression_statement";
const TOKEN_TREE: &str = "token_tree";
const SPACE: u16 = b' ' as u16;
const SEMICOLON: u16 = b';' as u16;
const LINE_FEED: u16 = b'\n' as u16;
const CARRIAGE_RETURN: u16 = b'\r' as u16;
const TAB: u16 = b'\t' as u16;

/// How deep the delimiters in a body may nest for it to be read.
///
/// invariant: reading a body recurses once per level of braces and once per macro inside another,
/// and so does no deeper than this. An overflowed stack ends the process, and with it the
/// findings of every other file.
/// decision: the number is the compiler's own default `recursion_limit`; code written by hand
/// stays far below it.
const DEEPEST_BODY: usize = 128;

/// Macros whose arguments are not code that runs where they are written.
///
/// decision: `matches!` takes a pattern, which the Rust adapter reads from its tokens. The others
/// describe code that is generated or, in `stringify!`, only spelled out, so its branches are not
/// branches of the function around it.
const OPAQUE_MACROS: [&str; 6] = [
    "matches",
    "quote",
    "quote_spanned",
    "parse_quote",
    "parse_quote_spanned",
    "stringify",
];

/// Where an invocation stands, which decides what its body can be read as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Among the items of a file, an inline module, an `impl`, or a trait.
    Items,
    /// Where a value or a statement stands.
    Expression,
}

/// Where an invocation stands, or `None` for one that is a type or a pattern, such as the
/// `Token![,]` in `Punctuated<Field, Token![,]>`: its tokens are no code that runs.
fn place_of(invocation: Node) -> Option<Place> {
    // One that ends in a semicolon is in a statement, also among items.
    let parent = statement_of(invocation).parent()?;
    let kind = parent.kind_name();
    let is_in_type_or_pattern = [
        "_type",
        "_pattern",
        "type_arguments",
        "trait_bounds",
        // Of a closure, patterns; of an `Fn(…)` bound, types.
        "parameters",
    ]
    .iter()
    .any(|ending| kind.ends_with(ending))
        || ["type", "return_type", "trait", "pattern"]
            .iter()
            .any(|field| {
                // A tuple struct has one `type` for each of its fields.
                parent
                    .children_by_field_name(field, &mut parent.walk())
                    .any(|child| child.id() == invocation.id())
            });
    match kind {
        _ if is_in_type_or_pattern => None,
        "source_file" | "declaration_list" => Some(Place::Items),
        _ => Some(Place::Expression),
    }
}

/// The statement an invocation is, with its semicolon, or else the invocation itself.
fn statement_of(invocation: Node) -> Node {
    invocation
        .parent()
        .filter(|parent| parent.kind_name() == EXPRESSION_STATEMENT)
        .unwrap_or(invocation)
}

/// Whether `#[cfg(test)]` stands in front of an invocation, among its attributes and comments.
fn is_test_only(invocation: Node, units: &[u16]) -> bool {
    let statement = statement_of(invocation);
    std::iter::successors(statement.prev_named_sibling(), |item| {
        item.prev_named_sibling()
    })
    .filter(|item| !is_comment(*item))
    .take_while(|item| item.kind_name() == "attribute_item")
    .any(|item| {
        let written = text_of(item, units);
        written.split_whitespace().collect::<String>() == "#[cfg(test)]"
    })
}

/// A text whose macro bodies are opened, as the parser reads it.
pub struct Reading {
    pub tree: Tree,
    /// Where each opened body is, with its delimiters, in UTF-16 units and ordered by start.
    pub bodies: Vec<Range<usize>>,
}

/// What to read instead of one invocation.
struct Opening {
    /// Where the invocation is, from its name to its closing delimiter.
    span: Range<usize>,
    /// The text to read there, as long as the span.
    units: Vec<u16>,
    /// Where its body is, and each body opened inside that one, ordered by start.
    bodies: Vec<Range<usize>>,
}

/// Rewrite, in place, every macro invocation under `root` whose body reads as Rust. `units` is
/// the text `root` was parsed from, without a syntax error, and `parser` is set to the Rust
/// grammar. Gives the rewritten text's tree, or `None` when nothing was rewritten.
///
/// invariant: no unit is added or removed and every line break stays, so a position in the
/// rewritten text is the same position in the original.
/// invariant: a body is rewritten only when it parses without an error, on its own and where it
/// stands, and, among items, holds nothing but items. Any other, such as that of
/// `json!({"key": 1})`, is left as the tokens it was, with all it holds.
pub fn open_bodies(parser: &mut Parser, units: &mut [u16], root: Node) -> Option<Reading> {
    let openings: Vec<Opening> = outermost_invocations(root)
        .into_iter()
        .filter_map(|invocation| opening_of(parser, units, invocation))
        .collect();
    apply_readable(parser, units, &openings)
}

/// Apply the openings that leave the text without a syntax error, and give the tree of the
/// result, or `None` when that is none of them.
///
/// decision: when the text with all of them has an error, each half is tried on its own, so one
/// body that does not fit where it stands costs only itself, and not every finding in the macros
/// of the file.
/// tradeoff: each such body costs a number of extra parses that grows with the logarithm of the
/// number of openings. A file without one is parsed once here.
fn apply_readable(parser: &mut Parser, units: &mut [u16], openings: &[Opening]) -> Option<Reading> {
    if openings.is_empty() {
        return None;
    }
    let mut opened = units.to_vec();
    for opening in openings {
        opened[opening.span.clone()].copy_from_slice(&opening.units);
    }
    if let Some(tree) = parse_without_error(parser, &opened) {
        units.copy_from_slice(&opened);
        let bodies = openings
            .iter()
            .flat_map(|opening| opening.bodies.iter().cloned())
            .collect();
        return Some(Reading { tree, bodies });
    }
    if openings.len() == 1 {
        return None;
    }
    let (first, second) = openings.split_at(openings.len() / 2);
    let before = apply_readable(parser, units, first);
    // The second half is parsed with the first one applied, so its tree holds both.
    match (before, apply_readable(parser, units, second)) {
        (Some(before), Some(after)) => Some(Reading {
            tree: after.tree,
            bodies: [before.bodies, after.bodies].concat(),
        }),
        (before, after) => after.or(before),
    }
}

fn parse_without_error(parser: &mut Parser, units: &[u16]) -> Option<Tree> {
    parser
        .parse_utf16_le(units, None)
        .filter(|tree| !tree.root_node().has_error())
}

/// What to read instead of an invocation, or `None` when its body does not read as Rust where it
/// stands.
fn opening_of(parser: &mut Parser, units: &[u16], invocation: Node) -> Option<Opening> {
    let place = place_of(invocation)?;
    let body = readable_body(invocation, units)?;
    let body_span = span_of(body);
    let mut text = BodyText {
        offset: body_span.start,
        units: units[body_span.clone()].to_vec(),
    };
    if is_braced(body) {
        text.rewrite_keywords(body);
    }
    let mut text = text.units;
    match (place, &mut text[..]) {
        // An expression on its own is a statement once it ends in a semicolon.
        (Place::Expression, _) => text.push(SEMICOLON),
        (Place::Items, [open, .., close]) if is_braced(body) => (*open, *close) = (SPACE, SPACE),
        (Place::Items, _) => return None,
    }
    let tree = parse_without_error(parser, &text)
        .filter(|tree| place == Place::Expression || holds_only_items(tree.root_node()))?;
    let inner = open_bodies(parser, &mut text, tree.root_node());
    text.truncate(body_span.len());

    let span = span_of(invocation).start..body_span.end;
    let mut read = units[span.start..body_span.start].to_vec();
    blank(&mut read);
    read.extend(text);
    let inner_bodies = inner.map_or_else(Vec::new, |reading| reading.bodies);
    let offset = body_span.start;
    Some(Opening {
        span,
        units: read,
        bodies: std::iter::once(body_span)
            .chain(
                inner_bodies
                    .into_iter()
                    .map(|inner| offset + inner.start..offset + inner.end),
            )
            .collect(),
    })
}

fn is_braced(tree: Node) -> bool {
    tree.child(0).is_some_and(|open| open.kind_name() == "{")
}

/// Whether the top level of a tree has declarations and no statement or expression.
fn holds_only_items(root: Node) -> bool {
    children(root).into_iter().all(|child| {
        let stated = child
            .child(0)
            .filter(|_| child.kind_name() == EXPRESSION_STATEMENT);
        let kind = stated.unwrap_or(child).kind_name();
        ["_item", "_declaration", "_comment"]
            .iter()
            .any(|ending| kind.ends_with(ending))
            || [
                "macro_invocation",
                "macro_definition",
                "associated_type",
                "empty_statement",
            ]
            .contains(&kind)
    })
}

/// The macro invocations under a node that are in no other invocation, in source order. Those
/// inside another are tokens of its body until that body is parsed.
fn outermost_invocations(root: Node) -> Vec<Node> {
    let (mut found, mut pending) = (Vec::new(), vec![root]);
    while let Some(node) = pending.pop() {
        if node.kind_name() == "macro_invocation" {
            found.push(node);
        } else {
            pending.extend(children(node).into_iter().rev());
        }
    }
    found
}

/// The delimited arguments of an invocation, unless there is nothing to read in them.
///
/// decision: an empty body holds nothing to read, and as `()` would be a unit value, so that
/// `todo!()` would look like a returned value.
/// decision: a macro under `#[cfg(test)]` is not read. Its items would stand beside production
/// code without the attribute, which the test-code rules look for in front of each item.
/// tradeoff: such a macro is not judged when test files are included either.
fn readable_body<'tree>(invocation: Node<'tree>, units: &[u16]) -> Option<Node<'tree>> {
    let path = text_of(invocation.child_by_field_name("macro")?, units);
    let name = path.rsplit("::").next().unwrap_or_default().trim();
    if OPAQUE_MACROS.contains(&name) || is_test_only(invocation, units) {
        return None;
    }
    children(invocation)
        .into_iter()
        .find(|part| part.kind_name() == TOKEN_TREE)
        .filter(|body| body.child_count() > EMPTY_BODY_TOKENS && !is_too_deep(*body))
}

/// Whether the delimiters in a body nest deeper than is read.
///
/// invariant: walks with a list of its own and not by recursion, since it guards the recursion.
fn is_too_deep(body: Node) -> bool {
    let mut pending = vec![(body, 1)];
    while let Some((tree, depth)) = pending.pop() {
        if depth > DEEPEST_BODY {
            return true;
        }
        pending.extend(
            children(tree)
                .into_iter()
                .filter(|child| child.kind_name() == TOKEN_TREE)
                .map(|child| (child, depth + 1)),
        );
    }
    false
}

/// The tokens of a body that holds nothing: its two delimiters.
const EMPTY_BODY_TOKENS: u32 = 2;

/// The text of a body while its keywords are rewritten.
struct BodyText {
    /// Where the body starts in the text its nodes were parsed from.
    offset: usize,
    units: Vec<u16>,
}

impl BodyText {
    /// The text from the start of one token to the end of another, as rewritten so far.
    fn between(&mut self, first: Node, last: Node) -> &mut [u16] {
        let (start, end) = (span_of(first).start, span_of(last).end);
        &mut self.units[start - self.offset..end - self.offset]
    }

    /// Whether a token is the given word, as rewritten so far.
    fn is_word(&mut self, token: Node, word: &str) -> bool {
        self.between(token, token)
            .iter()
            .copied()
            .eq(word.encode_utf16())
    }

    /// Replace the computation-expression keywords of a braced tree, and of the braces in it,
    /// by plain ones.
    ///
    /// invariant: the body of a macro in this tree is left alone; it is rewritten on its own.
    /// invariant: a comment may stand between any two tokens, so none is looked at.
    fn rewrite_keywords(&mut self, braced: Node) {
        let tokens: Vec<Node> = children(braced)
            .into_iter()
            .filter(|token| !is_comment(*token))
            .collect();
        if let [_, arrow, ..] = tokens[..]
            && arrow.kind_name() == "->"
            && let Some(end) = tokens.iter().find(|token| token.kind_name() == ";")
        {
            blank(self.between(arrow, *end));
        }
        for index in 0..tokens.len() {
            let token = tokens[index];
            // The `!` of a keyword is blank by now, so one that is left names a macro.
            let is_macro_body = index > 0 && self.is_word(tokens[index - 1], "!");
            if token.kind_name() != TOKEN_TREE {
                self.rewrite_keyword(&tokens[index..]);
            } else if is_braced(token) && !is_macro_body {
                self.rewrite_keywords(token);
            }
        }
    }

    /// Replace the keyword the tokens start with, if they start with one.
    fn rewrite_keyword(&mut self, tokens: &[Node]) {
        let [word, bang, rest @ ..] = tokens else {
            return;
        };
        let touches = bang.kind_name() == "!" && word.end_byte() == bang.start_byte();
        if !touches || !(self.is_before_space(*bang) || self.is_handled_try(*word, rest)) {
            return;
        }
        let keyword = self.between(*word, *word);
        match String::from_utf16_lossy(keyword).as_str() {
            "let" | "for" | "while" | "match" | "return" | "yield" => {}
            "and" => keyword.copy_from_slice(&"let".encode_utf16().collect::<Vec<_>>()),
            "do" => blank(keyword),
            "try" => self.separate_handler(rest),
            _ => return,
        }
        blank(self.between(*bang, *bang));
    }

    /// Whether a space, a tab, or a line break follows a `!`, which turns the word it touches into
    /// a keyword. A macro call, `and!(…)`, has none there, and a negation, `return !x`, does not
    /// touch the word.
    fn is_before_space(&self, bang: Node) -> bool {
        self.units
            .get(span_of(bang).end - self.offset)
            .is_some_and(|unit| [SPACE, TAB, LINE_FEED, CARRIAGE_RETURN].contains(unit))
    }

    /// Whether a word and the tokens after its `!` are a `try!{ … } with`, a keyword also without
    /// a space. Without the `with` it is a call of the macro `try!`.
    fn is_handled_try(&mut self, word: Node, tokens: &[Node]) -> bool {
        let [block, with, ..] = tokens else {
            return false;
        };
        self.is_word(word, "try") && is_braced(*block) && self.is_word(*with, "with")
    }

    /// Turn the `with pattern =>` between the two blocks of a `try!` into a semicolon. `tokens`
    /// are those that follow the `try!`: its block, and then the handler.
    ///
    /// decision: the handler is read as a plain block that follows the protected one. Rust has
    /// no handler to read it as, and an invented `if` or `match` would be named in a finding.
    /// tradeoff: the handler adds no branch of its own to a function's complexity; the branches
    /// inside both blocks count.
    fn separate_handler(&mut self, tokens: &[Node]) {
        let [_, with, pattern @ ..] = tokens else {
            return;
        };
        let arrow = pattern.iter().find(|token| token.kind_name() == "=>");
        if let Some(arrow) = arrow.filter(|_| self.is_word(*with, "with")) {
            let handler = self.between(*with, *arrow);
            blank(handler);
            handler[0] = SEMICOLON;
        }
    }
}

/// Overwrite a text with spaces, except its line breaks.
fn blank(units: &mut [u16]) {
    for unit in units {
        if ![LINE_FEED, CARRIAGE_RETURN].contains(unit) {
            *unit = SPACE;
        }
    }
}

fn is_comment(node: Node) -> bool {
    node.kind_name().ends_with("_comment")
}

fn text_of(node: Node, units: &[u16]) -> String {
    String::from_utf16_lossy(&units[span_of(node)])
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use super::*;
    use crate::{Grammar, ParsedSource};

    fn rust_parser() -> Parser {
        let mut parser = Parser::new();
        parser
            .set_language(&Grammar::Rust.compiled().unwrap())
            .unwrap();
        parser
    }

    /// The text the parser is given for a source, after its macro bodies are opened.
    fn opened(source: &str) -> String {
        let mut parser = rust_parser();
        let mut units: Vec<u16> = source.encode_utf16().collect();
        let tree = parser.parse_utf16_le(&units, None).unwrap();
        open_bodies(&mut parser, &mut units, tree.root_node());
        String::from_utf16(&units).unwrap()
    }

    /// The tree of a function with the given body, as the detectors get it.
    fn shape(body: &str) -> String {
        let source = format!("fn f() {{ {body} }}");
        let parsed = ParsedSource::parse_with_macro_bodies(Grammar::Rust, &source).unwrap();
        parsed.tree().root_node().to_sexp()
    }

    #[test]
    fn an_invocation_keeps_its_delimiters_and_loses_its_name() {
        assert_eq!(
            opened("fn f() { std::println!(\"é{}\", a); g(vec![1; 2], block! { a }) }"),
            "fn f() {              (\"é{}\", a); g(    [1; 2],        { a }) }"
        );
    }

    #[test]
    fn a_macro_inside_a_readable_body_is_opened_too() {
        assert_eq!(
            opened("fn f() { assert!(g(format!(\"{}\", a)) && b); }"),
            "fn f() {        (g(       (\"{}\", a)) && b); }"
        );
    }

    #[test]
    fn a_macro_around_items_loses_its_braces_too() {
        assert_eq!(
            opened(
                "cfg_a! { use b; cfg_b! { fn f() {} } m!(c); } impl A { cfg_a! { fn g(&self) {} } }"
            ),
            "         use b;          fn f() {}   m!(c);   impl A {          fn g(&self) {}   }"
        );
    }

    #[test]
    fn computation_expression_keywords_become_plain_ones() {
        assert_eq!(
            opened(
                "fn f() { result! {\n-> Result<_, E>;\nlet! a = b;\nand! c = d;\ndo! e;\nfor! x in y { let! z = x; }\nreturn! g; } }"
            ),
            "fn f() {         {\n                \nlet  a = b;\nlet  c = d;\n    e;\nfor  x in y { let  z = x; }\nreturn  g; } }"
        );
    }

    #[test]
    fn a_block_after_a_keyword_has_keywords_of_its_own() {
        assert_eq!(
            opened("fn f() { result! { return! { let! a = b; a } } }"),
            "fn f() {         { return  { let  a = b; a } } }"
        );
    }

    #[test]
    fn a_handler_is_a_block_after_the_protected_one() {
        assert_eq!(
            opened(
                "fn f() { result! { try! { let! a = b; return a; } with e => { do! c; return e; } } }"
            ),
            "fn f() {         { try  { let  a = b; return a; } ;         {     c; return e; } } }"
        );
    }

    #[test]
    fn a_body_that_is_not_rust_or_not_run_here_stays_as_it_is() {
        for source in [
            "fn f() { json!({\"a\": vec![1]}); }",
            "fn f() { select! { a = b => { c } } }",
            "fn f() { matches!(a, Some(1)); }",
            "fn f() { quote! { if a { b } } }",
            "fn f() { syn::parse_quote!(if a { b }) }",
            "fn f() { todo!() }",
            "fn f() { stringify!({ if a { b } }); }",
            "struct S(T![a], T![self]);",
            "fn f(a: impl Fn(T![a])) { |m!(a), b| c; }",
            "#[cfg(test)] m! { fn a() {} fn b() {} }",
            "#[cfg(test)]\n// why\n#[allow(x)] m! { fn a() {} }",
            "impl A { methods! { a; } }",
            "fn f(a: P<A, Token![..]>) -> T![..] { match a { m!(1) => 1 } }",
            "macro_rules! m { () => { vec![1] }; }",
        ] {
            assert_eq!(opened(source), source);
        }
    }

    #[test]
    fn a_negation_and_a_macro_named_like_a_keyword_are_no_keywords() {
        assert_eq!(
            opened("fn f() { m! { and!(a, b); return !c; } }"),
            "fn f() {    {     (a, b); return !c; } }"
        );
    }

    #[test]
    fn a_macro_after_a_block_statement_is_a_statement_of_its_own() {
        let tree = shape("if a { b(); } println!(\"x\", c); match d { _ => {} } vec![1].len();");
        assert!(!tree.contains("ERROR"), "{tree}");
        assert!(!tree.contains("function: (if_expression"), "{tree}");
        assert!(!tree.contains("index_expression"), "{tree}");
    }

    #[test]
    fn node_text_is_the_text_as_written() {
        let source = "fn f() { result! { let! a = b; } }";
        let parsed = ParsedSource::parse_with_macro_bodies(Grammar::Rust, source).unwrap();
        assert_eq!(parsed.text_of(parsed.tree().root_node()), source);
        assert!(shape("result! { let! a = b; }").contains("let_declaration"));
    }

    #[test]
    fn a_keyword_is_read_before_a_tab_and_a_handled_try_before_its_brace() {
        assert_eq!(
            opened("fn f() { m! { let!\ta = b; try!{ a } with e => { b }; } }"),
            "fn f() {    { let \ta = b; try { a } ;         { b }; } }"
        );
        let without_a_handler = "fn f() { m! { try!{ a }; } }";
        assert_eq!(opened(without_a_handler), without_a_handler);
    }

    #[test]
    fn comments_between_the_tokens_of_a_keyword_form_are_passed_over() {
        assert_eq!(
            opened("fn f() { m! { // what\n /* a */ -> R<_, E>;\n let! a = b; } }"),
            "fn f() {    { // what\n /* a */            \n let  a = b; } }"
        );
        assert_eq!(
            opened("fn f() { m! { try! { a } /* b */ with e => { c } } }"),
            "fn f() {    { try  { a } /* b */ ;         { c } } }"
        );
    }

    /// decision: the misfit is made by hand, since no source is known that gives one; this is what
    /// happens when `place_of` is wrong about a position.
    #[test]
    fn a_body_that_does_not_fit_where_it_stands_leaves_the_others_open() {
        let mut units: Vec<u16> = "fn f() { aa; bb; cc; }".encode_utf16().collect();
        let opening = |start: usize, text: &str| Opening {
            span: start..start + text.len(),
            units: text.encode_utf16().collect(),
            bodies: std::iter::once(start..start + text.len()).collect(),
        };
        let openings = [opening(9, "11"), opening(13, "}}"), opening(17, "33")];

        let reading = apply_readable(&mut rust_parser(), &mut units, &openings).unwrap();

        assert_eq!(
            String::from_utf16(&units).unwrap(),
            "fn f() { 11; bb; 33; }"
        );
        assert_eq!(reading.bodies, [9..11, 17..19]);
        let numbers = reading.tree.root_node().to_sexp();
        assert_eq!(numbers.matches("integer_literal").count(), 2);
    }

    #[test]
    fn a_body_nested_too_deep_is_left_and_does_not_exhaust_the_stack() {
        let nested = |[open, close]: [&str; 2], depth: usize| {
            format!(
                "fn f() {{ m!{} }}",
                open.repeat(depth) + "a" + &close.repeat(depth)
            )
        };
        let deepest = nested(["{", "}"], DEEPEST_BODY);
        assert_ne!(opened(&deepest), deepest);
        for source in [
            nested(["{", "}"], DEEPEST_BODY + 1),
            nested(["{", "}"], 50_000),
            nested(["(m!", ")"], 5_000).replace("m!a", "a"),
        ] {
            assert!(opened(&source) == source);
        }
    }

    #[test]
    fn each_opened_body_is_known_by_its_node() {
        let source = "fn f() { a!(b!(c)); (d); e! { g; h![1] }; !(i) }";
        let parsed = ParsedSource::parse_with_macro_bodies(Grammar::Rust, source).unwrap();
        let mut pending = vec![parsed.tree().root_node()];
        let mut bodies = Vec::new();
        while let Some(node) = pending.pop() {
            if parsed.is_macro_body(node) {
                bodies.push(parsed.text_of(node));
            }
            pending.extend(children(node).into_iter().filter(Node::is_named).rev());
        }
        // A block that is a statement has the same text twice, as the statement and as the block.
        bodies.dedup();
        assert_eq!(bodies, ["(b!(c))", "(c)", "{ g; h![1] }", "[1]"]);
    }
}
