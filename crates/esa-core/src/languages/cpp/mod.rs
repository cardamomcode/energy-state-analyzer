//! # C++
//!
//! Adapter for the `tree-sitter-cpp` grammar.

mod arms;
mod declarators;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::declarators::declares_function;
use self::recovery::error_handling_region;
use self::structure::{
    base_class_names, callable_views, class_name, function_heads, import_info, is_class_definition,
    is_explicit_constant, is_function_definition, is_static_method,
};
use self::validation::{
    boolean_literal_polarity, guarded_validation, return_type, typed_parameter, value_type,
};
use super::cognitive_syntax::{BooleanSyntax, classify};
use super::comparison_syntax::{ComparisonOperators, binary_comparisons};
use super::standard_library::is_cpp;
use super::structure::GenericBrackets;
use super::{
    ArgumentList, BooleanOperator, CasePatternSyntax, CognitiveStructure, LanguageAdapter,
    NodeKinds, condition_of,
};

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

/// Where the arguments of a call are.
const CALL_ARGUMENTS: ArgumentList = ArgumentList {
    list: "argument_list",
    call: "call_expression",
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Cpp,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_cpp,
    return_kinds: &["return_statement"],
    tail_value_kinds: &[],
    else_keyword: None,
    boolean_type_names: &["bool"],
    negation_prefixes: &["!", "not"],
    built_in_value_types: &[
        "string",
        "std::string",
        "char",
        "int",
        "long",
        "short",
        "uint",
        "size_t",
        "float",
        "double",
        "bool",
        "int8",
        "int16",
        "int32",
        "int64",
        "uint8",
        "uint16",
        "uint32",
        "uint64",
    ],
    parameter_grouping: "Group related parameters into a struct passed by const reference, or split the function.",
    null_literals: &["nullptr"],
    null_equality_operators: &["=="],
    import_brings_members_into_scope: false,
    member_import_fan_out_bar: None,
    module_scope_kinds: &[],
    is_class_definition,
    class_name,
    base_class_names,
    separate_declarations: |_, _| Vec::new(),
    is_static_method,
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    // C++ has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    is_signature: declares_function,
    kinds: NodeKinds {
        // The grammar has one kind for every number.
        number_literals: &[NUMBER_LITERAL],
        assignment: Some("declaration"),
        expression_statement: Some("expression_statement"),
        module: Some("translation_unit"),
        export_statement: None,
        string_literals: &["string_literal", "raw_string_literal"],
        block: Some(COMPOUND_STATEMENT),
        if_statement: Some(IF_STATEMENT),
        else_clause: Some("else_clause"),
        import_statement: Some("preproc_include"),
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    subscript_kinds: &["subscript_expression"],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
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
    is_function_definition,
    boolean_operator,
    is_try_else_clause: |_| false,
    dispatch: arms::dispatch,
    arm_syntax: arms::ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    // decision: C++ has no string that interpolates. A prefixed literal (`u8"…"`, `L"…"`) names
    // an encoding and decides like a plain one, so `s == L"on"` twice is one repeated string.
    is_formatted_or_interpolated_string: |_, _| false,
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
    value_type,
    callback_parameter_types: |_| None,
    distinct_type_advice: "a small value type (for example, a struct or enum class)",
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| {
        condition_of(node, &[IF_STATEMENT, CONDITIONAL_EXPRESSION], "condition")
    },
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &[
        "for_statement",
        "for_range_loop",
        "while_statement",
        "do_statement",
    ],
    function_heads,
    guarded_validation,
    typed_parameter,
    return_type,
    variable_reference_kinds: &["identifier", "field_expression", "qualified_identifier"],
    is_match_case_literal,
    is_boolean_literal: |node, _| boolean_literal_polarity(node).is_some(),
    is_positional_call_argument: |node| CALL_ARGUMENTS.holds(node),
    is_sole_call_argument: |node| CALL_ARGUMENTS.is_sole(node),
    boolean_label_advice: "C++ has no named arguments, so pass a named constant or a designated field of an aggregate",
    validated_type_advice: "returning a class with a private constructor and a static factory that checks",
    constant_advice: "a constexpr constant",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "an enum class",
    branch_chain_name: "if/else if",
    dispatch_advice: "a switch statement",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &["parenthesized_expression"],
    piped_into: |_, _| None,
    result_says_nothing: |_| false,
    member_access_reaches_modules: false,
    builtin_functions: &[
        "std::max",
        "std::min",
        "std::get",
        "std::to_string",
        "printf",
        "fprintf",
        "snprintf",
        "memcpy",
        "memset",
        "strcmp",
        "strlen",
    ],
    own_receiver_prefixes: &["this->"],
    calls_own_methods_by_plain_name: true,
    varying_parameter_kinds: &["=", "..."],
    uncounted_argument_kinds: &["parameter_pack_expansion"],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &["std::move", "std::forward"],
    is_constructor_name: |_| false,
};

/// C++ also spells the two operators as the words `and` and `or`.
const BOOLEANS: BooleanSyntax = BooleanSyntax {
    expression: BINARY_EXPRESSION,
    and: &["&&", "and"],
    or: &["||", "or"],
};

fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    BOOLEANS.operator_of(node)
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
        if owner.kind_name() == OPTIONAL_PARAMETER {
            return owner
                .child_by_field_name("default_value")
                .is_some_and(|value| {
                    node.start_byte() >= value.start_byte() && node.end_byte() <= value.end_byte()
                });
        }
        if owner.kind_name() == FUNCTION_DEFINITION {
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
    match node.kind_name() {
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

/// How a call is written. Every argument is passed by position.
///
/// invariant: a call that states template arguments has no name, since its callee holds types.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &[
        "identifier",
        "qualified_identifier",
        "namespace_identifier",
        "field_expression",
        "field_identifier",
        "this",
    ],
    member_kinds: &["field_expression"],
    argument: super::call_syntax::plain_argument,
};

#[cfg(all(test, feature = "cpp"))]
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
    fn a_switch_counts_its_working_cases_and_the_unmatched_path_unless_one_is_the_default() {
        let cases = "case 1: g(); return 1; case 2: g(); return 2;";
        let open = format!("int f(int x) {{ switch (x) {{ {cases} }} return 0; }}");
        let closed = format!("int f(int x) {{ switch (x) {{ {cases} default: g(); return 0; }} }}");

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
