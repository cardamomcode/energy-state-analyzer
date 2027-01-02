//! # Source
//!
//! Parsing text into a tree, and reading text and positions back out of it.

use std::fmt;
use std::ops::Range;

use tree_sitter::{LanguageError, Node, Parser, Point, Tree};

use crate::grammar::Grammar;
use crate::macro_bodies::open_bodies;

/// Bytes per UTF-16 code unit: the factor between the parser's offsets and code-unit offsets.
const BYTES_PER_UNIT: usize = 2;

/// A zero-based line and column, the column counted in UTF-16 code units.
///
/// invariant: the unit of the reference implementation's reports and of the Language Server
/// Protocol's default position encoding, so a position can be reported without conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Why a text could not be parsed. Neither case depends on the text.
#[derive(Debug)]
pub enum ParseError {
    /// The grammar was generated for a tree-sitter version this runtime does not load.
    IncompatibleGrammar {
        grammar: Grammar,
        reason: LanguageError,
    },
    /// The parser returned no tree, which it does only when cancelled or left without a language.
    NoTree(Grammar),
    /// The build leaves this grammar out: a WebAssembly module is built with one language.
    NotCompiled(Grammar),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompatibleGrammar { grammar, reason } => {
                write!(
                    f,
                    "the {} grammar cannot be loaded: {reason}",
                    grammar.language_id()
                )
            }
            Self::NoTree(grammar) => {
                write!(f, "the {} parser returned no tree", grammar.language_id())
            }
            Self::NotCompiled(grammar) => {
                write!(
                    f,
                    "the {} grammar is not part of this build",
                    grammar.language_id()
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// A parsed text: the tree together with the text it indexes into.
///
/// invariant: every node of `tree` has byte offsets into `units` viewed as UTF-16 bytes, so node
/// text and positions must be read through this type, never against the original UTF-8 string.
/// invariant: `units` is the text as written, also when `tree` was parsed from a rewritten one,
/// whose every position is the same.
pub struct ParsedSource {
    units: Vec<u16>,
    tree: Tree,
    /// Where each macro body that was read as code is, in UTF-16 units and ordered by start.
    macro_bodies: Vec<Range<usize>>,
}

impl ParsedSource {
    /// Parse `text` with `grammar`. Text with syntax errors still parses; its tree then contains
    /// error and missing nodes.
    ///
    /// decision: the text is handed to the parser as UTF-16, not UTF-8. The golden files were
    /// first recorded from an analyzer that parsed UTF-16, and with UTF-8 input the parser
    /// recovers from syntax errors differently (44 of 1028 broken fixture variants, and
    /// `kotlin/coherence/CohesiveValueType.kt` as written).
    /// tradeoff: one transcoded copy of the text per parse, in exchange for unchanged findings.
    /// invariant: a grammar the build leaves out is an error and never a panic, so a host that
    /// asks a one-language module for another language gets an answer.
    pub fn parse(grammar: Grammar, text: &str) -> Result<Self, ParseError> {
        Self::parse_by(&mut parser_of(grammar)?, grammar, text)
    }

    /// Parse `text` as `parse` does, and in Rust read the macro bodies that are Rust themselves
    /// as the code they hold (see `macro_bodies`). Node text is still the text as written.
    ///
    /// invariant: reading macro bodies never adds a syntax error. A file that has one already
    /// gives the tree `parse` gives, and a body that would add one stays as tokens.
    /// tradeoff: the text is parsed a second time, and each body on its own, in exchange for
    /// findings in code that would otherwise pass unread.
    pub fn parse_with_macro_bodies(grammar: Grammar, text: &str) -> Result<Self, ParseError> {
        let mut parser = parser_of(grammar)?;
        let parsed = Self::parse_by(&mut parser, grammar, text)?;
        if grammar != Grammar::Rust || parsed.tree.root_node().has_error() {
            return Ok(parsed);
        }
        let mut opened = parsed.units.clone();
        let reading = open_bodies(&mut parser, &mut opened, parsed.tree.root_node());
        Ok(match reading {
            Some(reading) => Self {
                units: parsed.units,
                tree: reading.tree,
                macro_bodies: reading.bodies,
            },
            None => parsed,
        })
    }

    fn parse_by(parser: &mut Parser, grammar: Grammar, text: &str) -> Result<Self, ParseError> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let tree = parser
            .parse_utf16_le(&units, None)
            .ok_or(ParseError::NoTree(grammar))?;
        Ok(Self {
            units,
            tree,
            macro_bodies: Vec::new(),
        })
    }

    /// The syntax tree. Its nodes borrow from this value.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The source text a node spans.
    pub fn text_of(&self, node: Node) -> String {
        String::from_utf16_lossy(self.units_of(node))
    }

    /// The UTF-16 units a node spans.
    pub fn units_of(&self, node: Node) -> &[u16] {
        &self.units[self.span_of(node)]
    }

    /// The offsets, in UTF-16 units from the start of the text, that a node spans.
    pub fn span_of(&self, node: Node) -> Range<usize> {
        span_of(node)
    }

    /// Whether a node is the whole body of a macro, with its delimiters. What looks like a
    /// parenthesized expression is then the arguments of a macro, whose value only the macro
    /// knows.
    pub fn is_macro_body(&self, node: Node) -> bool {
        let span = span_of(node);
        self.macro_bodies
            .binary_search_by_key(&span.start, |body| body.start)
            .is_ok_and(|found| self.macro_bodies[found] == span)
    }

    /// Where a node starts.
    pub fn start_of(&self, node: Node) -> Position {
        position(node.start_position())
    }

    /// Where a node ends: the position just past its last character.
    pub fn end_of(&self, node: Node) -> Position {
        position(node.end_position())
    }
}

/// A parser set to a grammar.
fn parser_of(grammar: Grammar) -> Result<Parser, ParseError> {
    let language = grammar.compiled().ok_or(ParseError::NotCompiled(grammar))?;
    let mut parser = Parser::new();
    parser
        .set_language(&language)
        .map_err(|reason| ParseError::IncompatibleGrammar { grammar, reason })?;
    Ok(parser)
}

/// The offsets, in UTF-16 units from the start of the parsed text, that a node spans.
pub(crate) fn span_of(node: Node) -> Range<usize> {
    node.start_byte() / BYTES_PER_UNIT..node.end_byte() / BYTES_PER_UNIT
}

fn position(point: Point) -> Position {
    Position {
        line: point.row,
        column: point.column / BYTES_PER_UNIT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// invariant: holds in a build with any set of languages, so it also covers the shape a
    /// WebAssembly module is built in.
    #[test]
    fn every_grammar_of_the_build_parses_and_any_other_is_an_error() {
        for grammar in Grammar::ALL {
            match (grammar.compiled(), ParsedSource::parse(grammar, "")) {
                (Some(_), Ok(parsed)) => assert_eq!(
                    parsed.start_of(parsed.tree().root_node()),
                    Position { line: 0, column: 0 }
                ),
                (None, Err(error)) => assert_eq!(
                    error.to_string(),
                    format!(
                        "the {} grammar is not part of this build",
                        grammar.language_id()
                    )
                ),
                (_, Ok(_)) => panic!("{} parsed without its grammar", grammar.language_id()),
                (_, Err(error)) => panic!("{error}"),
            }
        }
    }

    #[cfg(feature = "python")]
    #[test]
    fn columns_count_utf16_code_units_and_text_survives_the_round_trip() {
        // "é" is one code unit and two UTF-8 bytes; "😀" is two code units and four UTF-8 bytes.
        let parsed = ParsedSource::parse(Grammar::Python, "s = \"é😀\"; total = 1\n").unwrap();
        let root = parsed.tree().root_node();
        let second = root.named_child(1).unwrap();
        let string = root
            .named_child(0)
            .unwrap()
            .named_child(0)
            .unwrap()
            .child_by_field_name("right")
            .unwrap();

        assert_eq!(parsed.text_of(string), "\"é😀\"");
        assert_eq!(parsed.end_of(string), Position { line: 0, column: 9 });
        assert_eq!(
            parsed.start_of(second),
            Position {
                line: 0,
                column: 11
            }
        );
        assert_eq!(parsed.text_of(second), "total = 1");
    }

    #[cfg(feature = "python")]
    #[test]
    fn a_syntax_error_yields_a_tree_with_error_nodes() {
        let parsed = ParsedSource::parse(Grammar::Python, "def f(:\n    return 1\n").unwrap();
        assert!(parsed.tree().root_node().has_error());
    }

    /// With UTF-8 input the native parser gives up on this file and returns a root `ERROR` node;
    /// the reference keeps `source_file` with local errors. It pins the UTF-16 decision without
    /// needing Node.
    #[cfg(feature = "kotlin")]
    #[test]
    fn error_recovery_matches_the_reference_on_the_fixture_that_distinguishes_encodings() {
        use std::fs;
        use std::path::Path;

        use crate::kinds::NodeKind;

        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/test/fixtures/kotlin/coherence/CohesiveValueType.kt");
        let parsed =
            ParsedSource::parse(Grammar::Kotlin, &fs::read_to_string(fixture).unwrap()).unwrap();
        let root = parsed.tree().root_node();

        assert_eq!(root.kind_name(), "source_file");
        assert!(root.has_error());
    }
}
