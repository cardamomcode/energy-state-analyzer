//! # Rust
//!
//! Adapter for the `tree-sitter-rust` grammar.

mod callables;
mod control_flow;
mod imports;
mod literals;
mod structure;
mod test_code;
mod validation;

use esa_grammars::Grammar;
use esa_grammars::NodeKind;

use self::callables::{
    SOURCE_FILE, callable_views, function_heads, has_self_parameter, is_function_definition,
    referenced_type, typed_parameter,
};
use self::control_flow::{
    ARM_SYNTAX, FOR_EXPRESSION, IF_EXPRESSION, LOOP_EXPRESSION, MATCH_EXPRESSION, WHILE_EXPRESSION,
    boolean_operator, cognitive_structure, dispatch,
};
use self::imports::{import_info, is_re_export};
use self::literals::{
    BOOLEAN_LITERAL, CASE_PATTERNS, CHAR_LITERAL, FLOAT_LITERAL, INTEGER_LITERAL,
    SCOPED_IDENTIFIER, STRING_LITERAL, equality_comparisons, numeric_literal_text,
};
use self::structure::{IMPL_ITEM, class_name, separate_declarations};
use self::test_code::{is_inline_test_code, is_test_scope};
use self::validation::guarded_validation;
use super::standard_library::is_rust;
use super::{
    ArgumentList, GenericBrackets, KeyLookupSyntax, LanguageAdapter, NodeKinds, condition_of,
};

/// Where the arguments of a call are.
const CALL_ARGUMENTS: ArgumentList = ArgumentList {
    list: ARGUMENTS,
    call: CALL_EXPRESSION,
};

const CALL_EXPRESSION: &str = "call_expression";
const ARGUMENTS: &str = "arguments";
const IDENTIFIER: &str = "identifier";
const FIELD_EXPRESSION: &str = "field_expression";
/// A function a trait or an `extern` block declares without a body.
const FUNCTION_SIGNATURE_ITEM: &str = "function_signature_item";
pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Rust,
    import_info,
    is_re_export,
    is_type_only_import: |_| false,
    is_standard_library_import: is_rust,
    return_kinds: &["return_expression"],
    tail_value_kinds: &[
        "identifier",
        "scoped_identifier",
        "boolean_literal",
        "integer_literal",
        "float_literal",
        "string_literal",
        "unit_expression",
    ],
    else_keyword: None,
    boolean_type_names: &["bool"],
    negation_prefixes: &["!"],
    built_in_value_types: &[
        "String", "str", "char", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32",
        "u64", "u128", "usize", "f32", "f64", "bool",
    ],
    parameter_grouping: "Group related parameters into a struct, with a builder when fields are optional, or split the function.",
    null_literals: &["None"],
    null_equality_operators: &["=="],
    import_brings_members_into_scope: false,
    member_import_fan_out_bar: None,
    // decision: an inline `mod` is a grouping the author already made, so its free functions are
    // judged together and apart from the rest of the file.
    module_scope_kinds: &["mod_item"],
    // decision: an `impl` block owns its methods. A struct holds fields only, and methods must
    // not count as free functions.
    is_class_definition: |node| node.kind_name() == IMPL_ITEM,
    class_name,
    base_class_names: |_, _| Vec::new(),
    separate_declarations,
    // A method without a receiver has no instance to work on.
    is_static_method: |node, _| !has_self_parameter(node),
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    is_inline_test_code,
    is_test_scope,
    // decision: an `impl` of a trait is the contract's form. No two types can share it short of
    // a macro, so its header and its method signatures are not code written twice.
    implements_contract: |node| {
        node.kind_name() == IMPL_ITEM && node.child_by_field_name("trait").is_some()
    },
    is_signature: |node| node.kind_name() == FUNCTION_SIGNATURE_ITEM,
    kinds: NodeKinds {
        number_literals: &[INTEGER_LITERAL, FLOAT_LITERAL],
        assignment: Some("let_declaration"),
        expression_statement: Some("expression_statement"),
        module: Some(SOURCE_FILE),
        export_statement: None,
        string_literals: &[STRING_LITERAL, "raw_string_literal"],
        block: Some("block"),
        if_statement: Some(IF_EXPRESSION),
        else_clause: Some("else_clause"),
        import_statement: Some("use_declaration"),
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    subscript_kinds: &["index_expression"],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text,
    // The length of an array type is part of the type.
    is_structural_number: |node, _| {
        node.parent()
            .is_some_and(|parent| parent.kind_name() == "array_type")
    },
    is_explicit_constant: |node, _| {
        matches!(
            node.kind_name(),
            "const_item" | "static_item" | "enum_variant"
        )
    },
    is_default_parameter_value: |_| false,
    nesting_control_kinds: &[
        IF_EXPRESSION,
        FOR_EXPRESSION,
        WHILE_EXPRESSION,
        LOOP_EXPRESSION,
        MATCH_EXPRESSION,
    ],
    decision_kinds: &[
        IF_EXPRESSION,
        FOR_EXPRESSION,
        WHILE_EXPRESSION,
        LOOP_EXPRESSION,
        MATCH_EXPRESSION,
    ],
    callable_views,
    is_function_definition,
    boolean_operator,
    is_try_else_clause: |_| false,
    dispatch,
    arm_syntax: ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    is_formatted_or_interpolated_string: |_, _| false,
    equality_comparisons,
    membership_comparisons: |_, _| Vec::new(),
    case_patterns: CASE_PATTERNS,
    key_lookups: Some(KeyLookupSyntax {
        call: CALL_EXPRESSION,
        argument_list: ARGUMENTS,
        argument_item: None,
        method_name: |call, parsed| {
            call.child_by_field_name("function")
                .filter(|callee| callee.kind_name() == FIELD_EXPRESSION)
                .and_then(|callee| callee.child_by_field_name("field"))
                .map(|name| parsed.text_of(name))
        },
        max_arguments: 1,
        disqualifying_arguments: &[],
    }),
    else_if_branches: |_| Vec::new(),
    primitive_type_names: &[
        "bool", "char", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64",
        "u128", "usize", "f32", "f64", "String", "str",
    ],
    value_type: referenced_type,
    callback_parameter_types: super::callback_types::rust,
    distinct_type_advice: "a newtype struct or enum",
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| condition_of(node, &[IF_EXPRESSION], "condition"),
    match_string_cases: |_| None,
    // Errors are values in this language; there is no `try` statement to form a boundary.
    error_handling_region: |_| None,
    loop_kinds: &["for_expression", "while_expression", "loop_expression"],
    function_heads,
    guarded_validation,
    typed_parameter,
    return_type: |node, parsed| {
        node.child_by_field_name("return_type")
            .map(|stated| parsed.text_of(stated))
    },
    variable_reference_kinds: &[IDENTIFIER, FIELD_EXPRESSION, SCOPED_IDENTIFIER],
    is_match_case_literal: |node, _| {
        matches!(
            node.kind_name(),
            INTEGER_LITERAL | CHAR_LITERAL | BOOLEAN_LITERAL | STRING_LITERAL
        )
    },
    is_boolean_literal: |node, _| node.kind_name() == BOOLEAN_LITERAL,
    is_positional_call_argument: |node| CALL_ARGUMENTS.holds(node),
    is_sole_call_argument: |node| CALL_ARGUMENTS.is_sole(node),
    boolean_label_advice: "Rust has no named arguments, so bind it to a named local or constant",
    validated_type_advice: "returning a newtype whose only constructor checks the value, such as TryFrom or a parse function returning a Result",
    constant_advice: "a const item",
    guard_clauses_advice: "early returns, or let-else guards for patterns",
    guard_clause_advice: "an early return, or a let-else guard for a pattern",
    closed_set_advice: "an enum",
    branch_chain_name: "if/else if",
    dispatch_advice: "a match expression",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &[
        "try_expression",
        "await_expression",
        "parenthesized_expression",
    ],
    piped_into: |_, _| None,
    result_says_nothing: |name| {
        super::call_syntax::ends_in_type_name(name)
            || super::call_syntax::ends_in_one_of(name, &["new", "default", "builder"])
    },
    own_receiver_prefixes: &["self.", "Self::"],
    calls_own_methods_by_plain_name: false,
    types_written_by: None,
    separate_method_name: None,
    open_import_replaces_definitions: false,
    leaves_parameters_unwritten: |_| false,
    varying_parameter_kinds: &[],
    uncounted_argument_kinds: &[],
    names_by_arity: false,
    dictated_methods: &[
        "clone",
        "to_owned",
        "as_ref",
        "as_mut",
        "borrow",
        "borrow_mut",
        "as_str",
        "as_deref",
        "as_deref_mut",
        "iter",
        "iter_mut",
        "into_iter",
    ],
    dictated_functions: &["Arc::clone", "Rc::clone"],
    is_constructor_name: super::call_syntax::ends_in_type_name,
};

/// How a call is written. Every argument is passed by position.
///
/// invariant: a call that states type arguments, `parse::<u8>(text)`, has no name, since its
/// callee holds types.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &[
        "identifier",
        "scoped_identifier",
        FIELD_EXPRESSION,
        "field_identifier",
        "self",
        "crate",
        "super",
    ],
    member_kinds: &[FIELD_EXPRESSION],
    argument: super::call_syntax::plain_argument,
};

#[cfg(all(test, feature = "rust"))]
mod tests {
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::magic_string::magic_string;
    use crate::detectors::match_opportunity::match_opportunity;
    use crate::detectors::opaque_boolean::opaque_boolean;
    use crate::detectors::test_support::{Reported, rust_findings};
    use crate::options::{Options, Thresholds};

    const WITH_TEST_MODULE: &str = "const LIMIT: u32 = 30;\nfn f(x: u64, buffer: [u8; 16]) -> u64 {\n    configure(4, true);\n    enable(true);\n    x * 42u64 + 1_000 + 2_u8 as u64\n}\n#[cfg(test)]\nmod tests {\n    fn g() -> u32 { check(9, false, \"k\"); 9 }\n}\n";

    fn including_tests() -> Options {
        let mut options = Options::default();
        options.magic_number.include_test_files = true;
        options.opaque_boolean.include_test_files = true;
        options
    }

    /// The quoted or numeric subject of each finding's message, with its line.
    fn subjects(found: Vec<Reported>) -> Vec<(usize, String)> {
        found
            .into_iter()
            .map(|finding| {
                let subject = finding
                    .message
                    .split([' ', '.'])
                    .nth(2)
                    .unwrap_or_default()
                    .to_owned();
                (finding.line, subject)
            })
            .collect()
    }

    fn numbers(options: &Options) -> Vec<(usize, String)> {
        subjects(rust_findings(magic_number, WITH_TEST_MODULE, options))
    }

    #[test]
    fn constants_array_lengths_and_suffixed_allowlisted_numbers_are_not_magic() {
        assert_eq!(
            numbers(&Options::default()),
            [
                (2, "4".to_owned()),
                (4, "42u64".to_owned()),
                (4, "1_000".to_owned())
            ]
        );
    }

    #[test]
    fn literals_in_a_test_module_count_only_when_test_files_are_included() {
        assert_eq!(numbers(&including_tests()).len(), 5);

        let booleans = |options: &Options| -> Vec<usize> {
            rust_findings(opaque_boolean, WITH_TEST_MODULE, options)
                .into_iter()
                .map(|finding| finding.line)
                .collect()
        };
        assert_eq!(booleans(&Options::default()), [2]);
        assert_eq!(booleans(&including_tests()), [2, 8]);
    }

    #[test]
    fn literals_in_a_test_function_beside_production_code_count_only_when_test_files_are_included()
    {
        let source = "fn f(x: u64) -> u64 { x * 42 }\n#[test]\nfn t() { assert_eq!(f(1), 4242); check(9, false); }\n#[cfg(test)]\nfn helper() -> u64 { 4343 }\n#[inline]\nfn g() -> u64 { 4444 }\n";
        let lines = |options: &Options| -> Vec<usize> {
            rust_findings(magic_number, source, options)
                .into_iter()
                .map(|finding| finding.line)
                .collect()
        };
        assert_eq!(lines(&Options::default()), [0, 6]);
        assert_eq!(lines(&including_tests()), [0, 2, 2, 4, 6]);
        assert!(rust_findings(opaque_boolean, source, &Options::default()).is_empty());
        assert_eq!(
            rust_findings(opaque_boolean, source, &including_tests()).len(),
            1
        );
    }

    fn strings(source: &str) -> Vec<(usize, String)> {
        subjects(rust_findings(magic_string, source, &Options::default()))
    }

    #[test]
    fn a_string_in_the_pattern_of_matches_counts_also_inside_another_macro() {
        let source = "fn b(x: &str, y: Option<&str>) -> bool {\n    assert!(matches!(y, Some(\"gamma\")));\n    matches!(x, \"beta\") || matches!(x, \"beta\" | \"gamma\")\n}\n";
        assert_eq!(
            strings(source),
            [(1, "\"gamma\"".to_owned()), (2, "\"beta\"".to_owned())]
        );
    }

    #[test]
    fn the_first_argument_and_the_guard_of_matches_are_not_patterns() {
        let source = "fn c(x: &str) -> bool {\n    matches!(x, _ if x == \"delta\") || matches!(\"delta\", _)\n}\n";
        assert_eq!(strings(source), []);
    }

    #[test]
    fn arm_patterns_let_patterns_and_arm_guards_count_as_comparisons() {
        let source = "fn d(x: &str) -> u8 {\n    match x { \"eps\" => 1, v if v == \"zeta\" => 2, _ => 0 };\n    if let \"eps\" = x { 1 } else if x == \"zeta\" { 2 } else { 0 }\n}\n";
        assert_eq!(
            strings(source),
            [(1, "\"eps\"".to_owned()), (1, "\"zeta\"".to_owned())]
        );
    }

    #[test]
    fn a_literal_inside_a_constructor_is_what_an_equality_compares() {
        let wrapped = "fn f(x: Option<&str>) -> u8 {\n    if x == Some(\"a\") { 1 } else if x == Some(\"b\") { 2 } else if Some(\"c\") == x { 3 } else { 4 }\n}\n";
        let called = wrapped.replace("Some", "lower");
        let reported =
            |source: &str| rust_findings(match_opportunity, source, &Options::default()).len();
        assert_eq!(reported(wrapped), 1);
        assert_eq!(reported(&called), 0);
    }

    /// Every callable's complexity with its hotspots, however low.
    fn complexities(source: &str) -> Vec<(i64, Vec<(usize, i64)>)> {
        let options = Options {
            cyclomatic: Thresholds {
                medium: -1,
                high: 99,
            },
            ..Options::default()
        };
        rust_findings(cyclomatic, source, &options)
            .into_iter()
            .map(|finding| (finding.number(), finding.hotspots))
            .collect()
    }

    #[test]
    fn a_match_has_one_outcome_per_working_arm_and_a_closure_is_measured_on_its_own() {
        assert_eq!(
            complexities(
                "fn f(n: u8) -> u8 {\n    match n { 0 => { g(); 1 }, 1 => { g(); 2 }, _ => { g(); 3 } }\n}\n"
            ),
            [(3, vec![(1, 2)])]
        );
        assert_eq!(
            complexities(
                "fn k(a: bool, b: bool) -> bool { let c = |v: bool| v && a; c(a) || b }\n"
            ),
            [(2, vec![(0, 1)]), (2, vec![(0, 1)])]
        );
    }

    #[test]
    fn a_match_without_arms_is_one_path_and_lowers_nothing() {
        assert_eq!(
            complexities("fn h(e: Never) -> u8 {\n    match e {}\n}\n"),
            [(1, vec![])]
        );
    }
}
