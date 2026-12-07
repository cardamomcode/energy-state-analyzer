//! # C++
//!
//! Adapter for the `tree-sitter-cpp` grammar.

mod declarators;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, ParsedSource};

use self::recovery::{body_items, error_handling_region};
use self::structure::{
    base_class_names, callable_views, class_name, import_info, is_class_definition,
    is_explicit_constant, is_static_method,
};
use self::validation::{
    boolean_literal_polarity, guarded_validation, return_type, typed_parameter,
};
use super::cognitive_syntax::classify;
use super::comparison_syntax::{ComparisonOperators, binary_comparisons};
use super::standard_library::is_cpp;
use super::structure::GenericBrackets;
use super::{
    BooleanOperator, CasePatternSyntax, CognitiveStructure, FunctionHead, LanguageAdapter,
    NodeKinds,
};
use crate::traversal::{children, named_children};

const FUNCTION_DEFINITION: &str = "function_definition";
const COMPOUND_STATEMENT: &str = "compound_statement";
const IF_STATEMENT: &str = "if_statement";
const FOR_STATEMENT: &str = "for_statement";
const FOR_RANGE_LOOP: &str = "for_range_loop";
const WHILE_STATEMENT: &str = "while_statement";
const DO_STATEMENT: &str = "do_statement";
const CATCH_CLAUSE: &str = "catch_clause";
const CONDITIONAL_EXPRESSION: &str = "conditional_expression";
const SWITCH_STATEMENT: &str = "switch_statement";
const BINARY_EXPRESSION: &str = "binary_expression";
const NUMBER_LITERAL: &str = "number_literal";
const OPTIONAL_PARAMETER: &str = "optional_parameter_declaration";
const HEXADECIMAL_PREFIX: &str = "0x";

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["=="],
    not_equal: &["!="],
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Cpp,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_cpp,
    module_scope_kinds: &[],
    is_class_definition,
    class_name,
    base_class_names,
    is_static_method,
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    // C++ has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_module: |_, _| false,
    kinds: NodeKinds {
        // The grammar has one kind for every number.
        integer_literal: Some(NUMBER_LITERAL),
        float_literal: None,
        assignment: Some("declaration"),
        expression_statement: Some("expression_statement"),
        module: Some("translation_unit"),
        export_statement: None,
        string_literal: Some("string_literal"),
        comment: Some("comment"),
        block: Some(COMPOUND_STATEMENT),
        if_statement: Some(IF_STATEMENT),
        else_clause: Some("else_clause"),
        import_statement: Some("preproc_include"),
        import_from_statement: None,
        additional_import_kinds: &[],
        parameters: Some("parameter_list"),
    },
    subscript_kinds: &["subscript_expression"],
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    is_explicit_constant,
    is_default_parameter_value,
    nesting_control_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOR_RANGE_LOOP,
        WHILE_STATEMENT,
        DO_STATEMENT,
        "try_statement",
        SWITCH_STATEMENT,
    ],
    decision_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOR_RANGE_LOOP,
        WHILE_STATEMENT,
        DO_STATEMENT,
        CATCH_CLAUSE,
        CONDITIONAL_EXPRESSION,
        SWITCH_STATEMENT,
    ],
    callable_views,
    is_function_definition: |node| node.kind() == FUNCTION_DEFINITION,
    boolean_operator,
    is_try_else_clause: |_| false,
    cyclomatic_branch_count,
    cognitive_structure,
    // decision: a prefixed literal (`u8"…"`, `L"…"`) carries an encoding, so it is not a plain
    // string. A raw string has its own node kind and is never asked about.
    is_formatted_or_interpolated_string: |node, parsed| !parsed.text_of(node).starts_with('"'),
    equality_comparisons: |node, parsed| {
        binary_comparisons(&EQUALITY_OPERATORS, BINARY_EXPRESSION, node, parsed)
    },
    membership_comparisons: |_, _| Vec::new(),
    // A `switch` takes integral and enumeration values only; there are no string cases.
    case_patterns: CasePatternSyntax {
        wrappers: &[],
        is_pattern_slot: |_, _, _| false,
    },
    key_lookups: None,
    else_if_branches: |_| Vec::new(),
    primitive_type_names: &[
        "bool",
        "char",
        "char8_t",
        "char16_t",
        "char32_t",
        "double",
        "float",
        "int",
        "long",
        "long double",
        "long int",
        "long long",
        "long long int",
        "short",
        "short int",
        "signed",
        "signed char",
        "signed int",
        "signed long",
        "signed long int",
        "signed long long",
        "signed long long int",
        "signed short",
        "signed short int",
        "string",
        "std::string",
        "unsigned",
        "unsigned char",
        "unsigned int",
        "unsigned long",
        "unsigned long int",
        "unsigned long long",
        "unsigned long long int",
        "unsigned short",
        "unsigned short int",
        "wchar_t",
    ],
    value_type: |stated| stated,
    distinct_type_advice: "a small value type (for example, a struct or enum class)",
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| {
        matches!(node.kind(), IF_STATEMENT | CONDITIONAL_EXPRESSION)
            .then(|| node.child_by_field_name("condition"))
            .flatten()
    },
    match_string_cases: |_| None,
    error_handling_region,
    function_logical_items: body_items,
    // One definition node is one function.
    function_heads: |node| {
        vec![FunctionHead {
            parameters_root: node,
            body: node,
        }]
    },
    guarded_validation,
    typed_parameter,
    return_type,
    variable_reference_kinds: &["identifier", "field_expression", "qualified_identifier"],
    is_match_case_literal,
    is_boolean_literal: |node, _| boolean_literal_polarity(node).is_some(),
    is_positional_call_argument: |node| {
        node.parent()
            .filter(|arguments| arguments.kind() == "argument_list")
            .and_then(|arguments| arguments.parent())
            .is_some_and(|call| call.kind() == "call_expression")
    },
    is_sole_call_argument: |node| {
        node.parent()
            .is_some_and(|arguments| arguments.named_child_count() == 1)
    },
    boolean_label_advice: "C++ has no named arguments, so pass a named constant or a designated field of an aggregate",
};

fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    if node.kind() != BINARY_EXPRESSION {
        return None;
    }
    children(node)
        .into_iter()
        .find_map(|child| match child.kind() {
            "&&" | "and" => Some(BooleanOperator::And),
            "||" | "or" => Some(BooleanOperator::Or),
            _ => None,
        })
}

/// A `switch` has one outcome per case, plus the unmatched path unless one case is the default.
fn cyclomatic_branch_count(node: Node, _parsed: &ParsedSource) -> Option<usize> {
    if node.kind() != SWITCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind() == "case_statement")
        .collect();
    let has_default = cases.iter().any(|case| {
        children(*case)
            .into_iter()
            .any(|child| child.kind() == "default")
    });
    Some(cases.len() + usize::from(!has_default))
}

fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 7] = [
        IF_STATEMENT,
        FOR_STATEMENT,
        FOR_RANGE_LOOP,
        WHILE_STATEMENT,
        DO_STATEMENT,
        CATCH_CLAUSE,
        SWITCH_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}

/// Whether a literal is part of a parameter's default value: it starts after the `=` of the
/// nearest optional parameter around it.
///
/// invariant: the search goes outward and stops at the first function definition, so a literal
/// in a function body is never a default value of an enclosing declaration.
fn is_default_parameter_value(node: Node) -> bool {
    for owner in std::iter::successors(node.parent(), |owner| owner.parent()) {
        if owner.kind() == OPTIONAL_PARAMETER {
            return children(owner)
                .into_iter()
                .find(|child| child.kind() == "=")
                .is_some_and(|equals| node.start_byte() > equals.start_byte());
        }
        if owner.kind() == FUNCTION_DEFINITION {
            return false;
        }
    }
    false
}

/// Whether a literal can label a `switch` case: a character, or a number that is not a float.
///
/// decision: the grammar has one kind for integers and floats, so the spelling decides. A `.`
/// or an exponent marks a float. A hexadecimal integer may contain `e`, so after `0x` only `p`
/// is an exponent.
fn is_match_case_literal(node: Node, parsed: &ParsedSource) -> bool {
    match node.kind() {
        "char_literal" => true,
        NUMBER_LITERAL => {
            let text = parsed.text_of(node).to_lowercase();
            let exponent = if text.starts_with(HEXADECIMAL_PREFIX) {
                'p'
            } else {
                'e'
            };
            !text.contains(['.', exponent])
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::match_opportunity::match_opportunity;
    use crate::detectors::parameter_count::parameter_count;
    use crate::detectors::test_support::cpp_findings;
    use crate::options::Options;

    fn complexities(source: &str) -> Vec<i64> {
        let mut options = Options::default();
        options.cyclomatic.medium = 0;
        cpp_findings(cyclomatic, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect()
    }

    #[test]
    fn a_function_and_each_lambda_in_it_are_callables() {
        assert_eq!(
            complexities("int f() { auto g = [] { return 1; }; return g(); }"),
            [1, 1]
        );
    }

    #[test]
    fn a_switch_counts_its_cases_and_the_unmatched_path_unless_one_is_the_default() {
        let cases = "case 1: return 1; case 2: return 2;";
        let open = format!("int f(int x) {{ switch (x) {{ {cases} }} return 0; }}");
        let closed = format!("int f(int x) {{ switch (x) {{ {cases} default: return 0; }} }}");

        assert_eq!(complexities(&open), [3]);
        assert_eq!(complexities(&closed), [3]);
    }

    #[test]
    fn the_word_operators_are_boolean_operators_too() {
        assert_eq!(
            complexities("bool f(bool a, bool b, bool c) { return a and b or c; }"),
            [3]
        );
    }

    #[test]
    fn plain_optional_and_variadic_parameters_count_and_captures_do_not() {
        let mut options = Options::default();
        options.parameter_count.medium = 0;
        let counts: Vec<i64> = cpp_findings(
            parameter_count,
            "void f(int a, int b = 2) { int k = a; auto g = [k, b](int x) { return x + k; }; }",
            &options,
        )
        .iter()
        .map(|finding| finding.number())
        .collect();

        assert_eq!(counts, [2, 1]);
    }

    #[test]
    fn default_values_enumerators_and_constants_are_not_magic_numbers() {
        let source = "enum E { A = 7 };\nconst int LIMIT = 30;\nint f(int a = 10 + 20) { const int local = 40; return a * 50; }\n";
        let found = cpp_findings(magic_number, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert!(found[0].message.starts_with("Magic number: 50."));
    }

    #[test]
    fn integers_in_any_radix_and_characters_can_be_case_labels_but_floats_cannot() {
        let chain = |values: [&str; 3]| {
            let [a, b, c] = values;
            format!(
                "int f(int x) {{ if (x == {a}) {{ return 1; }} else if (x == {b}) {{ return 2; }} else if (x == {c}) {{ return 3; }} return 0; }}"
            )
        };
        let reported =
            |values| cpp_findings(match_opportunity, &chain(values), &Options::default()).len();

        assert_eq!(reported(["1", "0x1E", "'c'"]), 1);
        assert_eq!(reported(["1", "2.5", "3"]), 0);
        assert_eq!(reported(["1", "2e3", "3"]), 0);
        assert_eq!(reported(["1", "0x1p3", "3"]), 0);
    }
}
