//! # Diagnostics
//!
//! What a client is told about one document: each finding as a diagnostic of the Language
//! Server Protocol, or the one diagnostic that says why the document could not be analyzed.

use esa_core::violation::{Severity, Violation};
use serde_json::{Value, json};

/// The name a client shows beside each diagnostic, the same as the editor extension shows.
const SOURCE: &str = "Energy State Analyzer";

/// The protocol's numbers for how serious a diagnostic is.
const ERROR: u8 = 1;
const WARNING: u8 = 2;
const INFORMATION: u8 = 3;

/// What ends a line of a document, and what precedes it in a document with Windows line ends.
const LINE_FEED: char = '\n';
const CARRIAGE_RETURN: char = '\r';
const UNDERSCORE: u16 = b'_' as u16;

/// The protocol's severity for a finding's: high is an error, medium a warning, and low
/// information, as in the editor extension.
fn severity_number(severity: Severity) -> u8 {
    match severity {
        Severity::High => ERROR,
        Severity::Medium => WARNING,
        Severity::Low => INFORMATION,
    }
}

/// Whether a UTF-16 code unit continues a word: a letter, a digit, an underscore, or half of a
/// character outside the basic plane, which is never split.
fn continues_word(unit: u16) -> bool {
    match char::from_u32(u32::from(unit)) {
        Some(character) => character.is_alphanumeric() || unit == UNDERSCORE,
        None => true,
    }
}

/// The column just past what a finding at `column` of `line` marks, both in UTF-16 code units.
///
/// decision: a finding is a position, not a span, so the marked text is the word that starts
/// there, or the one character there when no word does. A client underlines that, and not the
/// rest of the line, which for a finding about a function would be its whole signature.
/// invariant: the end is never before `column` and never past the end of the line, except that
/// a position at or past the end of the line marks nothing and ends where it starts.
fn end_column(line: &str, column: usize) -> usize {
    let units: Vec<u16> = line.encode_utf16().collect();
    let word = units
        .iter()
        .skip(column)
        .take_while(|unit| continues_word(**unit))
        .count();
    (column + word.max(1)).min(units.len()).max(column)
}

/// A stretch of one line, from the column `start` up to but not including the column `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    line: usize,
    start: usize,
    end: usize,
}

impl Span {
    /// The first character of a document, marking nothing.
    const TOP: Span = Span {
        line: 0,
        start: 0,
        end: 0,
    };

    /// What a finding marks in the text whose lines are `lines`. A finding on a line the text
    /// does not have marks nothing.
    fn of(finding: &Violation, lines: &[&str]) -> Self {
        let line = lines.get(finding.line).copied().unwrap_or_default();
        Span {
            line: finding.line,
            start: finding.column,
            end: end_column(line, finding.column),
        }
    }

    /// The span as the protocol writes a range.
    fn range(self) -> Value {
        json!({
            "start": {"line": self.line, "character": self.start},
            "end": {"line": self.line, "character": self.end},
        })
    }
}

/// One finding as a diagnostic. `lines` are the lines of the text the finding was found in.
///
/// invariant: the code is the rule's stable identifier and links to the rule's documentation
/// page, as in a SARIF report.
fn diagnostic(finding: &Violation, lines: &[&str]) -> Value {
    json!({
        "range": Span::of(finding, lines).range(),
        "severity": severity_number(finding.severity),
        "code": finding.rule.id(),
        "codeDescription": {"href": finding.rule.help_uri()},
        "source": SOURCE,
        "message": finding.message,
    })
}

/// The diagnostics of a document's findings, one per finding and in the findings' order.
///
/// decision: findings on one line are not joined into one diagnostic, as the editor extension
/// joins them for its own inline display. A client lists every diagnostic of a line, and one
/// diagnostic per finding keeps each rule's code and link.
pub fn of_findings(findings: &[Violation], text: &str) -> Vec<Value> {
    let lines: Vec<&str> = text
        .split(LINE_FEED)
        .map(|line| line.trim_end_matches(CARRIAGE_RETURN))
        .collect();
    findings
        .iter()
        .map(|finding| diagnostic(finding, &lines))
        .collect()
}

/// The diagnostic of a document that could not be analyzed, at its first character.
///
/// decision: the problem is shown as a diagnostic and not in a message window. It recurs with
/// every edit until its cause is fixed, and a diagnostic replaces the one before it and goes
/// away with the cause, where a window would open again each time.
pub fn of_failure(problem: &str) -> Value {
    json!({
        "range": Span::TOP.range(),
        "severity": ERROR,
        "source": SOURCE,
        "message": problem,
    })
}

#[cfg(test)]
mod tests {
    use esa_core::violation::Rule;

    use super::*;

    /// A zero-based line and column.
    struct Position {
        line: usize,
        column: usize,
    }

    fn finding(severity: Severity, at: Position) -> Violation {
        Violation {
            line: at.line,
            column: at.column,
            rule: Rule::Magic,
            severity,
            message: "a magic number".to_owned(),
            hotspots: Vec::new(),
            measure: None,
        }
    }

    #[test]
    fn a_finding_marks_the_word_at_its_position_with_its_rule_and_severity() {
        let text = "x = 1\r\n    return total * 42\r\n";
        let at = Position {
            line: 1,
            column: 11,
        };

        let diagnostics = of_findings(&[finding(Severity::Medium, at)], text);

        assert_eq!(
            diagnostics,
            [json!({
                "range": {
                    "start": {"line": 1, "character": 11},
                    "end": {"line": 1, "character": 16},
                },
                "severity": WARNING,
                "code": "ESA006",
                "codeDescription": {"href": Rule::Magic.help_uri()},
                "source": SOURCE,
                "message": "a magic number",
            })]
        );
    }

    #[test]
    fn severities_are_error_warning_and_information() {
        let numbers = [Severity::High, Severity::Medium, Severity::Low].map(severity_number);
        assert_eq!(numbers, [ERROR, WARNING, INFORMATION]);
    }

    #[test]
    fn the_marked_text_is_a_word_or_one_character_and_stays_on_the_line() {
        assert_eq!(end_column("f(x_1, y)", 2), 5, "a word");
        assert_eq!(
            end_column("f(x_1, y)", 1),
            2,
            "a character that starts no word"
        );
        assert_eq!(
            end_column("a = 𝒳𝒴 + 1", 4),
            8,
            "characters of two units each"
        );
        assert_eq!(end_column("ab", 2), 2, "the end of the line");
        assert_eq!(end_column("ab", 7), 7, "past the end of the line");
    }

    #[test]
    fn a_finding_on_a_line_the_text_does_not_have_marks_nothing() {
        let at = Position { line: 9, column: 3 };
        let diagnostics = of_findings(&[finding(Severity::Low, at)], "x = 1\n");
        let nothing = Span {
            line: 9,
            start: 3,
            end: 3,
        };
        assert_eq!(diagnostics[0]["range"], nothing.range());
    }

    #[test]
    fn a_failure_is_one_error_at_the_first_character() {
        let failure = of_failure("Invalid configuration .esaconfig.json: nope");
        assert_eq!(failure["range"], Span::TOP.range());
        assert_eq!(failure["severity"], ERROR);
        assert_eq!(
            failure["message"],
            "Invalid configuration .esaconfig.json: nope"
        );
    }
}
