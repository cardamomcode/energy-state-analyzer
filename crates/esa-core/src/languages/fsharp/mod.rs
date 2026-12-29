//! # F#
//!
//! Adapter for the `tree-sitter-fsharp` grammar.
//!
//! The grammar has no block node: the branches of an `if`, `for`, or `while` are direct
//! children of the construct. `else` is not a node either; an else-if chain is `elif_expression`
//! children, or an `if` nested in the else position. Types are read only where they are written;
//! inferred types are not resolved.

mod arguments;
mod control_flow;
mod declarations;
mod expressions;
mod recovery;

use esa_grammars::Grammar;
use esa_grammars::NodeKind;

use self::arguments::{
    call_site, is_boolean_literal, is_positional_call_argument, is_sole_call_argument, piped_into,
    result_says_nothing,
};
use self::control_flow::{
    ARM_SYNTAX, CONTROL_KINDS, IF_EXPRESSION, boolean_operator, cognitive_structure, dispatch,
    else_if_branches,
};
use self::declarations::{
    FUNCTION_DEFINITION, callable_views, function_heads, import_info, is_function_definition,
    return_type, typed_parameter,
};
use self::expressions::{
    CONST, STRING, VARIABLE_REFERENCE, equality_comparisons, match_string_cases,
};
use self::recovery::error_handling_region;
use super::standard_library::is_dotnet;
use super::structure::GenericBrackets;
use super::validation_syntax::{GuardSyntax, extract};
use super::{
    BooleanLiteralPolarity, CasePatternSyntax, FieldSlot, LanguageAdapter, NodeKinds, condition_of,
};

const INT: &str = "int";
const FLOAT: &str = "float";
/// What the grammar puts inside an interpolated string.
const FORMAT_STRINGS: [&str; 2] = ["format_string", "format_triple_quoted_string"];
/// Every kind that is one number: the plain decimal ones, `xint` for `0xFF`, `0o17`, and `0b101`,
/// and the node the grammar puts around a literal with a type suffix (`10L` is an `int64` holding
/// an `int`).
///
/// invariant: a suffixed literal is reported once, as its whole text; the detector does not
/// visit what is inside a literal.
/// tradeoff: a float written as its bit pattern (`0x4045000000000000LF`) has no value the
/// analyzer reads, so it is never reported.
const NUMBER_LITERALS: [&str; 17] = [
    INT,
    "xint",
    FLOAT,
    "sbyte",
    "byte",
    "int16",
    "uint16",
    "int32",
    "uint32",
    "int64",
    "uint64",
    "nativeint",
    "unativeint",
    "ieee32",
    "ieee64",
    "bignum",
    "decimal",
];

static GUARD_SYNTAX: GuardSyntax = GuardSyntax {
    containers: &["sequential_expression"],
    conditional: IF_EXPRESSION,
    rejections: &[],
    return_kind: None,
    failure_calls: &[
        "invalidArg",
        "invalidArgf",
        "failwith",
        "failwithf",
        "raise",
    ],
    empty_values: &["()", "None"],
    is_non_executable: |_| false,
    boolean_literal_value: |node, parsed| {
        if !is_boolean_literal(node, parsed) {
            return None;
        }
        match parsed.text_of(node).as_str() {
            "true" => Some(BooleanLiteralPolarity::True),
            "false" => Some(BooleanLiteralPolarity::False),
            _ => None,
        }
    },
    // A signature in this language cannot carry a narrowing to its callers.
    preserves_checked_information: |_, _, _| false,
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::FSharp,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_dotnet,
    return_kinds: &[],
    tail_value_kinds: &[],
    else_keyword: Some("else"),
    boolean_type_names: &["bool", "Boolean"],
    negation_prefixes: &["not"],
    built_in_value_types: &[
        "string", "String", "char", "Char", "byte", "bytes", "int", "uint", "int8", "int16",
        "int32", "int64", "uint8", "uint16", "uint32", "uint64", "bigint", "decimal", "float",
        "double", "bool", "Boolean", "unit", "obj", "object", "Object",
    ],
    parameter_grouping: "Group related parameters into a record, or split the function.",
    null_literals: &["null"],
    null_equality_operators: &["="],
    import_brings_members_into_scope: true,
    member_import_fan_out_bar: None,
    module_scope_kinds: &["module_defn"],
    // decision: classes are not modeled. The type definition node also covers records, unions,
    // and modules, and every function is still covered by the free-function checks.
    is_class_definition: |_| false,
    class_name: |_, _| None,
    base_class_names: |_, _| Vec::new(),
    separate_declarations: |_, _| Vec::new(),
    is_static_method: |_, _| false,
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    // F# has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    // decision: a body is never left out here, or a declaration without one names no parameters.
    is_signature: |_| false,
    kinds: NodeKinds {
        number_literals: &NUMBER_LITERALS,
        // invariant: a `let` is the same node in every scope, and the detector asks where it
        // stands: a module-level `let` names its literal, and one inside a function does not,
        // as a local variable does not in the other languages.
        assignment: Some(FUNCTION_DEFINITION),
        expression_statement: None,
        module: Some("declaration_expression"),
        export_statement: None,
        string_literals: &[STRING, "verbatim_string", "triple_quoted_string"],
        block: None,
        if_statement: Some(IF_EXPRESSION),
        else_clause: None,
        import_statement: Some("import_decl"),
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    // Indexing is written `.[i]` and has no node of its own.
    subscript_kinds: &[],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    // A module-level `let` and an enum case are the ways to name a constant.
    is_explicit_constant: |node, _| node.kind_name() == "enum_type_case",
    is_default_parameter_value: |_| false,
    nesting_control_kinds: &CONTROL_KINDS,
    decision_kinds: &CONTROL_KINDS,
    callable_views,
    is_function_definition,
    boolean_operator,
    is_try_else_clause: |_| false,
    dispatch,
    arm_syntax: ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    // invariant: `$"…"` holds a format node, with or without a value to fill in.
    is_formatted_or_interpolated_string: |node, _| {
        crate::traversal::named_children(node)
            .into_iter()
            .any(|part| FORMAT_STRINGS.contains(&part.kind_name()))
    },
    equality_comparisons,
    membership_comparisons: |_, _| Vec::new(),
    case_patterns: CasePatternSyntax {
        wrappers: &[
            CONST,
            "disjunct_pattern",
            "conjunct_pattern",
            "identifier_pattern",
            "paren_pattern",
            "repeat_pattern",
            "list_pattern",
            "array_pattern",
            "cons_pattern",
            "as_pattern",
        ],
        is_pattern_slot: |parent, child, _| {
            FieldSlot {
                parent_kind: "rule",
                field: "pattern",
            }
            .holds(parent, child)
        },
    },
    key_lookups: None,
    else_if_branches,
    primitive_type_names: &["string", "int", "float", "bool"],
    value_type: |stated| stated,
    callback_parameter_types: |_| None,
    distinct_type_advice: "a single-case union type",
    // A named argument is optional at the call site, so it does not prevent a positional call.
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| condition_of(node, &[IF_EXPRESSION], "guard"),
    match_string_cases,
    error_handling_region,
    loop_kinds: &["for_expression", "while_expression"],
    function_heads,
    guarded_validation: |head, parsed| extract(&GUARD_SYNTAX, head, parsed),
    typed_parameter,
    return_type,
    // The node's text is already the whole, possibly dotted, name.
    variable_reference_kinds: &[VARIABLE_REFERENCE],
    is_match_case_literal: |node, _| matches!(node.kind_name(), STRING | INT | FLOAT),
    is_boolean_literal,
    is_positional_call_argument,
    is_sole_call_argument,
    boolean_label_advice: "Name it at the call site with named-argument syntax (name = true)",
    validated_type_advice: "returning a single-case union with a private constructor and a tryCreate function that returns a Result",
    constant_advice: "a named let binding or a [<Literal>] value",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "a discriminated union",
    branch_chain_name: "if/elif",
    dispatch_advice: "a match expression",
    call_site,
    result_passthrough_kinds: &["paren_expression"],
    piped_into,
    result_says_nothing,
    member_access_reaches_modules: true,
    builtin_functions: &[
        "defaultArg",
        "failwith",
        "failwithf",
        "invalidArg",
        "invalidOp",
        "nullArg",
        "raise",
        "sprintf",
        "printf",
        "printfn",
        "eprintf",
        "eprintfn",
        "string",
        "int",
        "float",
        "box",
        "unbox",
        "ignore",
        "fst",
        "snd",
        "not",
        "max",
        "min",
        "abs",
        "round",
        "id",
    ],
    own_receiver_prefixes: &["this.", "self."],
    calls_own_methods_by_plain_name: false,
    varying_parameter_kinds: &["argument_patterns"],
    uncounted_argument_kinds: &[],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: |name| !name.contains('.') && super::call_syntax::ends_in_type_name(name),
};

#[cfg(all(test, feature = "fsharp"))]
mod tests {
    use crate::analyze::Document;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::magic_string::magic_string;
    use crate::detectors::match_opportunity::match_opportunity;
    use crate::detectors::parse_dont_validate::parse_dont_validate;
    use crate::detectors::test_support::fsharp_findings;
    use crate::options::Options;
    use crate::violation::Violation;

    pub const CALLS: &str = "module M\n\nlet limit = 30\n\nlet f x =\n    configure 4 true\n    enable true\n    setField (name = \"alpha\")\n    setField (name = \"alpha\")\n    if x = \"beta\" then 1 elif x = \"beta\" then 2 elif \"gamma\" = x then 3 else x * 50\n";

    /// The line of each finding of one detector, under default options.
    pub fn lines(detector: fn(&Document) -> Vec<Violation>, source: &str) -> Vec<usize> {
        fsharp_findings(detector, source, &Options::default())
            .into_iter()
            .map(|finding| finding.line)
            .collect()
    }

    #[test]
    fn a_module_level_value_names_its_number_and_other_numbers_are_magic() {
        assert_eq!(lines(magic_number, CALLS), [5, 9, 9]);
    }

    #[test]
    fn a_number_in_another_radix_or_with_a_suffix_is_one_magic_number() {
        let source = "module M\n\nlet f x =\n    let a = x + 0xFF + 0o17 + 0b101\n    let b = int64 x + 10L + 0x10uy + 1L\n    a + int b + int (2.5f + 3.5m)\n";
        let found = fsharp_findings(magic_number, source, &Options::default());
        let subjects: Vec<&str> = found
            .iter()
            .filter_map(|finding| finding.message.strip_prefix("Magic number: "))
            .filter_map(|rest| rest.split(". Consider").next())
            .collect();
        assert_eq!(
            subjects,
            ["0xFF", "0o17", "0b101", "10L", "0x10uy", "2.5f", "3.5m"]
        );
    }

    #[test]
    fn a_named_argument_is_not_a_comparison_with_a_string() {
        let found = fsharp_findings(magic_string, CALLS, &Options::default());
        let subjects: Vec<&str> = found
            .iter()
            .filter_map(|finding| finding.message.split('"').nth(1))
            .collect();
        assert_eq!(subjects, ["beta"]);
    }

    #[test]
    fn a_literal_on_either_side_of_a_comparison_is_unwrapped() {
        let chain = |last: &str| {
            format!("let f x =\n    if x = 1 then 1 elif x = 2 then 2 elif {last} then 3 else 4\n")
        };
        assert_eq!(lines(match_opportunity, &chain("x = 3")), [1]);
        assert_eq!(lines(match_opportunity, &chain("3 = x")), [1]);
        assert_eq!(
            lines(magic_string, "let f x y = \"beta\" = x || \"beta\" = y\n"),
            [0]
        );
    }

    #[test]
    fn only_a_module_level_let_names_its_number() {
        let source = "module M\n\nlet limit = 30\n\nlet f x =\n    let inner = 40\n    x + inner\n";
        assert_eq!(lines(magic_number, source), [5]);
    }

    #[test]
    fn a_failing_guard_followed_by_the_input_is_a_validator() {
        let source = "module M\n\nlet check (name: string) =\n    if name = \"\" then invalidArg \"name\" \"empty\"\n    name\n";
        assert_eq!(lines(parse_dont_validate, source), [3]);
    }
}
