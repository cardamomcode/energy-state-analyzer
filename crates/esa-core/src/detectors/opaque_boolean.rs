//! # Opaque boolean
//!
//! Reports a bare `true` or `false` passed by position among other arguments: at the call site it
//! says nothing about what it switches. Test files are left out unless the run includes them.

use crate::analyze::Document;
use crate::test_file::is_test_file;
use crate::traversal::{Step, walk};
use crate::violation::{Rule, Severity, Violation};

/// Report every positional boolean literal that shares its call with other arguments, in source
/// order, at low severity.
///
/// decision: a sole boolean argument is not reported. It is still opaque for a callee such as
/// `configure(true)`, but syntax cannot tell that from `setVisible(true)` or `Ok(true)`, the
/// callee is often a dependency the caller cannot change, and naming the argument makes pervasive
/// calls such as C#'s `ConfigureAwait(false)` worse. A flag parameter in the project's own code is
/// a declaration-side concern.
/// decision: test assertions routinely pass expected true/false values by position, so this rule
/// shares the magic rules' test-file exemption and opt-in.
/// invariant: a test file yields nothing unless the options include test files.
pub fn opaque_boolean(document: &Document) -> Vec<Violation> {
    if !document.options.opaque_boolean.include_test_files && is_test_file(document.file_name) {
        return Vec::new();
    }
    let language = document.language;
    let skips_test_scopes = !document.options.opaque_boolean.include_test_files;
    let mut literals = Vec::new();
    let mut steps = walk(document.parsed.tree().root_node());
    while let Some(step) = steps.next() {
        let Step::Enter(node) = step else { continue };
        if skips_test_scopes && (language.is_test_scope)(node, document.parsed) {
            steps.skip_children();
        } else if (language.is_boolean_literal)(node, document.parsed)
            && (language.is_positional_call_argument)(node)
            && !(language.is_sole_call_argument)(node)
        {
            literals.push(node);
        }
    }
    literals
        .into_iter()
        .map(|literal| {
            let start = document.parsed.start_of(literal);
            Violation {
                line: start.line,
                column: start.column,
                rule: Rule::OpaqueBoolean,
                severity: Severity::Low,
                message: format!(
                    "Opaque boolean literal: a bare '{}' passed positionally among other arguments tells the reader nothing without checking the callee's signature. {} — or better, split into two clearly named functions (e.g. enableX()/disableX()) or use an enum.",
                    document.parsed.text_of(literal),
                    language.boolean_label_advice
                ),
                hotspots: Vec::new(),
                measure: None,
            }
        })
        .collect()
}

#[cfg(all_languages)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectors::test_support::{python_findings, python_findings_in};
    use crate::options::Options;

    /// The reported literals as `(line, column)`.
    fn positions(source: &str) -> Vec<(usize, usize)> {
        python_findings(opaque_boolean, source, &Options::default())
            .into_iter()
            .map(|finding| (finding.line, finding.column))
            .collect()
    }

    #[test]
    fn a_boolean_among_other_positional_arguments_is_reported() {
        let found = python_findings(opaque_boolean, "connect(host, True)\n", &Options::default());

        assert_eq!(
            (found[0].line, found[0].column, found[0].severity),
            (0, 14, Severity::Low)
        );
        assert_eq!(
            found[0].message,
            "Opaque boolean literal: a bare 'True' passed positionally among other arguments tells the reader nothing without checking the callee's signature. Name it at the call site with a keyword argument — or better, split into two clearly named functions (e.g. enableX()/disableX()) or use an enum."
        );
    }

    #[test]
    fn each_boolean_of_a_call_is_reported_in_source_order() {
        assert_eq!(
            positions("f(True, x, False)\ng(y, f(True, False))\n"),
            [(0, 2), (0, 11), (1, 7), (1, 13)]
        );
    }

    #[test]
    fn a_sole_argument_a_keyword_argument_and_a_boolean_outside_a_call_are_not() {
        assert!(
            positions(
                "set_visible(True)\nconnect(host, retry=True)\nx = (a, True)\nflag = False\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_keyword_argument_beside_it_still_makes_it_one_of_several() {
        assert_eq!(positions("connect(True, retry=3)\n"), [(0, 8)]);
    }

    #[test]
    fn a_test_file_is_skipped_unless_test_files_are_included() {
        let mut options = Options::default();
        assert!(
            python_findings_in(
                "test_net.py",
                opaque_boolean,
                "connect(host, True)\n",
                &options
            )
            .is_empty()
        );

        options.opaque_boolean.include_test_files = true;
        assert_eq!(
            python_findings_in(
                "test_net.py",
                opaque_boolean,
                "connect(host, True)\n",
                &options
            )
            .len(),
            1
        );
    }
}
