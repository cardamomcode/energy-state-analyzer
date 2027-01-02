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
//! `readable_body` (which have a body to read, and as what) → `opened_body` (the text to read
//! instead) → `BodyText` (the table above).

use tree_sitter::{Node, Parser};

use crate::kinds::NodeKind;
use crate::source::span_of;

const EXPRESSION_STATEMENT: &str = "expression_statement";
const TOKEN_TREE: &str = "token_tree";
const SPACE: u16 = b' ' as u16;
const SEMICOLON: u16 = b';' as u16;
const LINE_FEED: u16 = b'\n' as u16;
const CARRIAGE_RETURN: u16 = b'\r' as u16;

/// Macros whose arguments are not code that runs where they are written.
///
/// decision: `matches!` takes a pattern, which the Rust adapter reads from its tokens. The others
/// describe code that is generated, so its branches are not branches of the function around it.
const OPAQUE_MACROS: [&str; 5] = [
    "matches",
    "quote",
    "quote_spanned",
    "parse_quote",
    "parse_quote_spanned",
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
    let parent = invocation.parent().and_then(|parent| {
        if parent.kind_name() == EXPRESSION_STATEMENT {
            parent.parent()
        } else {
            Some(parent)
        }
    })?;
    let kind = parent.kind_name();
    let is_in_type_or_pattern = ["_type", "_pattern", "type_arguments", "trait_bounds"]
        .iter()
        .any(|ending| kind.ends_with(ending))
        || ["type", "return_type", "trait", "pattern"]
            .iter()
            .filter_map(|field| parent.child_by_field_name(field))
            .any(|child| child.id() == invocation.id());
    match kind {
        _ if is_in_type_or_pattern => None,
        "source_file" | "declaration_list" => Some(Place::Items),
        _ => Some(Place::Expression),
    }
}

/// Rewrite, in place, every macro invocation under `root` whose body reads as Rust. `units` is
/// the text `root` was parsed from, and `parser` is set to the Rust grammar.
///
/// invariant: no unit is added or removed and every line break stays, so a position in the
/// rewritten text is the same position in the original.
/// invariant: a body is rewritten only when it parses without an error on its own, and, among
/// items, holds nothing but items. Any other, such as that of `json!({"key": 1})`, is left as
/// the tokens it was, with all it holds.
pub fn open_bodies(parser: &mut Parser, units: &mut [u16], root: Node) {
    for invocation in outermost_invocations(root) {
        let Some((place, body)) = place_of(invocation).zip(readable_body(invocation, units)) else {
            continue;
        };
        if let Some(text) = opened_body(parser, units, place, body) {
            let span = span_of(body);
            blank(&mut units[span_of(invocation).start..span.start]);
            units[span].copy_from_slice(&text);
        }
    }
}

/// The text to read instead of a body, as long as the body, or `None` when it does not read as
/// Rust where it stands.
fn opened_body(parser: &mut Parser, units: &[u16], place: Place, body: Node) -> Option<Vec<u16>> {
    let span = span_of(body);
    let mut text = BodyText {
        offset: span.start,
        units: units[span].to_vec(),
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
    let tree = parser.parse_utf16_le(&text, None).filter(|tree| {
        let root = tree.root_node();
        !root.has_error() && (place == Place::Expression || holds_only_items(root))
    })?;
    open_bodies(parser, &mut text, tree.root_node());
    text.truncate(span_of(body).len());
    Some(text)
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
fn readable_body<'tree>(invocation: Node<'tree>, units: &[u16]) -> Option<Node<'tree>> {
    let path = text_of(invocation.child_by_field_name("macro")?, units);
    let name = path.rsplit("::").next().unwrap_or_default().trim();
    if OPAQUE_MACROS.contains(&name) {
        return None;
    }
    children(invocation)
        .into_iter()
        .find(|part| part.kind_name() == TOKEN_TREE)
        .filter(|body| body.child_count() > EMPTY_BODY_TOKENS)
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
    fn rewrite_keywords(&mut self, braced: Node) {
        let tokens = children(braced);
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
        if !self.is_keyword_bang(*word, *bang) {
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

    /// Whether `bang` turns the word before it into a keyword: it touches the word, and a space
    /// or a line break follows. A macro call, `and!(…)`, has no space there, and a negation,
    /// `return !x`, has one before the `!`.
    fn is_keyword_bang(&self, word: Node, bang: Node) -> bool {
        bang.kind_name() == "!"
            && word.end_byte() == bang.start_byte()
            && self
                .units
                .get(span_of(bang).end - self.offset)
                .is_some_and(|unit| [SPACE, LINE_FEED, CARRIAGE_RETURN].contains(unit))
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

    /// The text the parser is given for a source, after its macro bodies are opened.
    fn opened(source: &str) -> String {
        let mut parser = Parser::new();
        parser
            .set_language(&Grammar::Rust.compiled().unwrap())
            .unwrap();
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
}
