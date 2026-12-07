//! # Suppressions
//!
//! `esa-ignore` directives in source comments are applied after every detector has run. A
//! directive covers its own line, or a whole file with `esa-ignore-file`, optionally for named
//! rules only. A directive that names an unknown rule or suppresses nothing becomes a low-severity
//! finding itself, so stale suppressions stay visible.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::options::RuleSelection;
use crate::text::{is_js_blank, js_trim};
use crate::violation::{Rule, Severity, Violation};

/// What a directive covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// Its own line and, when nothing but the comment is on that line, the line below.
    Line {
        standalone: bool,
    },
    File,
}

/// Which rules a directive names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Named {
    /// A bare directive: every rule.
    Every,
    /// The recognized names of an explicit list, which may be none.
    ///
    /// invariant: a list of only misspelled names suppresses nothing; it never falls back to
    /// "every rule".
    Listed(BTreeSet<Rule>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Directive {
    line: usize,
    column: usize,
    scope: Scope,
    named: Named,
    unknown_names: Vec<String>,
}

/// A `#`, `//`, or `%` comment marker, `esa-ignore`, an optional `-file`, and an optional
/// `: rule, rule` list, reaching the end of the line.
///
/// decision: directives are found in raw text, not in comment nodes — the marker is the same in
/// every language while each grammar represents comments differently.
/// invariant: the two character classes are JavaScript's `\s` and `\w`, the classes the reference
/// engine applies; `text::is_js_whitespace` is the same whitespace set.
/// decision: the percent marker matches a whole run, because Erlang writes line comments as `%%`;
/// matching one `%` would leave another before the match and make a directive on its own line
/// look like trailing code.
static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    const S: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
    let pattern = format!(
        r"(//|#|%+)[{S}]*esa-ignore(?P<file>-file)?(?::[{S}]*(?P<names>[A-Za-z0-9_,{S}-]+))?[{S}]*$"
    );
    // The pattern is a constant; failing to compile it is a programming error.
    Regex::new(&pattern).expect("the directive pattern compiles")
});

fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn parse_names(raw: &str) -> (Named, Vec<String>) {
    if is_js_blank(raw) {
        return (Named::Every, Vec::new());
    }
    let tokens = raw
        .split(',')
        .map(js_trim)
        .filter(|token| !token.is_empty());
    let (mut rules, mut unknown) = (BTreeSet::new(), Vec::new());
    for token in tokens {
        match Rule::from_name(token) {
            Some(rule) => drop(rules.insert(rule)),
            None => unknown.push(token.to_owned()),
        }
    }
    (Named::Listed(rules), unknown)
}

fn parse_directives(source: &str) -> Vec<Directive> {
    source
        .split('\n')
        .enumerate()
        .filter_map(|(line, text)| {
            let captures = DIRECTIVE.captures(text)?;
            let start = captures.get(0)?.start();
            let before = &text[..start];
            let (named, unknown_names) =
                parse_names(captures.name("names").map_or("", |list| list.as_str()));
            let scope = match captures.name("file") {
                Some(_) => Scope::File,
                None => Scope::Line {
                    standalone: is_js_blank(before),
                },
            };
            Some(Directive {
                line,
                column: utf16_length(before),
                scope,
                named,
                unknown_names,
            })
        })
        .collect()
}

impl Directive {
    fn covers(&self, violation: &Violation) -> bool {
        let line_covered = match self.scope {
            Scope::File => true,
            Scope::Line { standalone } => {
                violation.line == self.line || (standalone && violation.line == self.line + 1)
            }
        };
        let rule_covered = match &self.named {
            Named::Every => true,
            Named::Listed(rules) => rules.contains(&violation.rule),
        };
        line_covered && rule_covered
    }

    /// Whether the directive could have been written for a rule that is switched off in this run.
    fn may_target_disabled_rule(&self, rules: &RuleSelection) -> bool {
        match &self.named {
            Named::Every => Rule::ALL.iter().any(|rule| !rules.is_enabled(*rule)),
            Named::Listed(named) => named.iter().any(|rule| !rules.is_enabled(*rule)),
        }
    }

    fn note(&self, message: String) -> Violation {
        Violation {
            line: self.line,
            column: self.column,
            rule: Rule::Suppression,
            severity: Severity::Low,
            message,
            hotspots: Vec::new(),
            measure: None,
        }
    }

    fn unknown_names_note(&self) -> Option<Violation> {
        (!self.unknown_names.is_empty()).then(|| {
            self.note(format!(
                "esa-ignore names unknown violation type(s): {}.",
                self.unknown_names.join(", ")
            ))
        })
    }

    fn unused_note(&self) -> Violation {
        let scope = if self.scope == Scope::File {
            "file-wide "
        } else {
            ""
        };
        self.note(format!(
            "Unused {scope}esa-ignore — no matching violation found. Remove it or fix the type list."
        ))
    }
}

/// Drop the findings that directives in `source` suppress, then append a finding for every
/// directive that names an unknown rule or suppressed nothing.
///
/// invariant: each finding is credited to the first directive that covers it; findings that
/// remain keep their order, and directive findings follow them in directive order.
/// decision: a directive is not reported as unused when it may target a rule that is switched off
/// — the finding it suppresses was never produced, so a partial run cannot tell a stale directive
/// from a needed one and must not tell users to delete it.
pub fn apply_suppressions(
    violations: Vec<Violation>,
    source: &str,
    rules: &RuleSelection,
) -> Vec<Violation> {
    let directives = parse_directives(source);
    let mut used = vec![false; directives.len()];
    let mut remaining: Vec<Violation> = violations
        .into_iter()
        .filter(|violation| {
            match directives
                .iter()
                .position(|directive| directive.covers(violation))
            {
                Some(index) => {
                    used[index] = true;
                    false
                }
                None => true,
            }
        })
        .collect();

    for (directive, used) in directives.iter().zip(used) {
        remaining.extend(directive.unknown_names_note());
        if !used && !directive.may_target_disabled_rule(rules) {
            remaining.push(directive.unused_note());
        }
    }
    remaining
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(line: usize, rule: Rule) -> Violation {
        Violation {
            line,
            column: 0,
            rule,
            severity: Severity::Medium,
            message: "m".to_owned(),
            hotspots: vec![],
            measure: None,
        }
    }

    fn apply(findings: Vec<Violation>, source: &str) -> Vec<(usize, usize, Rule, String)> {
        apply_suppressions(findings, source, &RuleSelection::All)
            .into_iter()
            .map(|violation| {
                (
                    violation.line,
                    violation.column,
                    violation.rule,
                    violation.message,
                )
            })
            .collect()
    }

    const UNUSED: &str =
        "Unused esa-ignore — no matching violation found. Remove it or fix the type list.";

    #[test]
    fn source_without_directives_keeps_every_finding() {
        assert_eq!(
            apply(vec![finding(0, Rule::Nesting)], "if x:\n    pass\n").len(),
            1
        );
    }

    #[test]
    fn a_trailing_directive_covers_only_its_own_line() {
        let source = "a  # esa-ignore: nesting\nb\n";
        let left = apply(
            vec![finding(0, Rule::Nesting), finding(1, Rule::Nesting)],
            source,
        );

        assert_eq!(left, [(1, 0, Rule::Nesting, "m".to_owned())]);
    }

    #[test]
    fn a_standalone_directive_also_covers_the_next_line_and_no_further() {
        let source = "  # esa-ignore: nesting\na\nb\n";
        let left = apply(
            vec![finding(1, Rule::Nesting), finding(2, Rule::Nesting)],
            source,
        );

        assert_eq!(left, [(2, 0, Rule::Nesting, "m".to_owned())]);
    }

    #[test]
    fn a_typed_directive_leaves_other_rules_alone_and_a_bare_one_takes_all() {
        let typed = apply(
            vec![finding(0, Rule::Nesting), finding(0, Rule::Magic)],
            "a # esa-ignore: magic\n",
        );
        assert_eq!(typed, [(0, 0, Rule::Nesting, "m".to_owned())]);

        assert_eq!(
            apply(
                vec![finding(0, Rule::Nesting), finding(0, Rule::Magic)],
                "a // esa-ignore\n"
            ),
            []
        );
    }

    #[test]
    fn a_file_directive_covers_every_line() {
        let source = "a\nb\n%% esa-ignore-file: nesting, complexity\n";
        assert_eq!(
            apply(
                vec![finding(0, Rule::Nesting), finding(1, Rule::Complexity)],
                source
            ),
            []
        );
    }

    #[test]
    fn an_unused_directive_is_reported_at_its_own_position() {
        assert_eq!(
            apply(vec![], "é = 1  # esa-ignore: nesting\n"),
            [(0, 7, Rule::Suppression, UNUSED.to_owned())]
        );
        assert_eq!(
            apply(vec![], "# esa-ignore-file\n")[0].3,
            "Unused file-wide esa-ignore — no matching violation found. Remove it or fix the type list."
        );
    }

    #[test]
    fn unknown_names_are_reported_and_never_suppress_everything() {
        let left = apply(
            vec![finding(0, Rule::Nesting)],
            "a # esa-ignore: nseting, wat\n",
        );

        assert_eq!(left[0], (0, 0, Rule::Nesting, "m".to_owned()));
        assert_eq!(
            left[1].3,
            "esa-ignore names unknown violation type(s): nseting, wat."
        );
        assert_eq!(left[2].3, UNUSED);
    }

    #[test]
    fn only_the_first_covering_directive_is_credited() {
        let source = "# esa-ignore-file: nesting\na # esa-ignore: nesting\n";
        let left = apply(vec![finding(1, Rule::Nesting)], source);

        assert_eq!(left, [(1, 2, Rule::Suppression, UNUSED.to_owned())]);
    }

    #[test]
    fn a_directive_that_may_target_a_switched_off_rule_is_not_called_unused() {
        let only_nesting = RuleSelection::Only(BTreeSet::from([Rule::Nesting]));
        let source = "a # esa-ignore: magic\nb # esa-ignore\nc # esa-ignore: nesting\n";

        let notes = apply_suppressions(vec![], source, &only_nesting);

        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].line, 2);
    }

    #[test]
    fn text_that_only_resembles_a_directive_is_ignored() {
        for source in [
            "esa-ignore: nesting\n",
            "a # esa-ignore: nesting b!\n",
            "a # esa-ignore:\n",
            "a # esa-ignored\n",
        ] {
            assert_eq!(
                apply(vec![finding(0, Rule::Nesting)], source).len(),
                1,
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_carriage_return_before_the_line_end_is_whitespace() {
        assert_eq!(
            apply(
                vec![finding(0, Rule::Nesting)],
                "a # esa-ignore: nesting\r\nb\r\n"
            ),
            []
        );
    }
}
