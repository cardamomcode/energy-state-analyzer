//! # C#
//!
//! Adapter for the `tree-sitter-c-sharp` grammar.

mod arms;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::recovery::error_handling_region;
use self::structure::{
    anonymous_binding, base_class_names, class_name, import_info, is_class_definition,
    is_explicit_constant, is_function_definition, is_static_method, parameters_of,
};
use self::validation::{
    BOOLEAN_LITERAL, PARAMETER, guarded_validation, return_type, typed_parameter,
};
use super::cognitive_syntax::{BooleanSyntax, classify};
use super::comparison_syntax::{ComparisonOperators, binary_comparisons};
use super::standard_library::is_dotnet;
use super::structure::{CallableRole, GenericBrackets};
use super::{
    BooleanOperator, CallableView, CasePatternSyntax, CognitiveStructure, FunctionHead,
    LanguageAdapter, NodeKinds, condition_of,
};
use crate::traversal::{children, named_children};

/// Where the arguments of a call sit: each argument is wrapped in an `argument`, which this list
/// holds. Named through `super`, as an extra import name would pass the member fan-out bar.
const CALL_ARGUMENTS: super::ArgumentList = super::ArgumentList {
    list: "argument_list",
    call: "invocation_expression",
};
const IF_STATEMENT: &str = "if_statement";
const FOR_STATEMENT: &str = "for_statement";
const FOREACH_STATEMENT: &str = "foreach_statement";
const WHILE_STATEMENT: &str = "while_statement";
const DO_STATEMENT: &str = "do_statement";
const CATCH_CLAUSE: &str = "catch_clause";
const CONDITIONAL_EXPRESSION: &str = "conditional_expression";
const SWITCH_STATEMENT: &str = "switch_statement";
const SWITCH_SECTION: &str = "switch_section";
const BINARY_EXPRESSION: &str = "binary_expression";
const INTEGER_LITERAL: &str = "integer_literal";
/// How a `switch` section that matches anything begins; with one, a `switch` has no unmatched
/// path.
const DEFAULT: &str = "default";

/// decision: methods, constructors, and local functions are all function definitions: each has a
/// parameter list and a body whose complexity a reader of the program has to follow.
const NAMED_FUNCTION_KINDS: [&str; 3] = [
    "method_declaration",
    "constructor_declaration",
    "local_function_statement",
];
const DELEGATE_DECLARATION: &str = "delegate_declaration";
const ANONYMOUS_FUNCTION_KINDS: [&str; 2] = ["lambda_expression", "anonymous_method_expression"];

/// The pattern nodes a constant pattern can sit in, inside `switch` cases and `is` expressions.
const PATTERN_WRAPPERS: [&str; 10] = [
    "constant_pattern",
    "or_pattern",
    "and_pattern",
    "negated_pattern",
    "parenthesized_pattern",
    "recursive_pattern",
    "positional_pattern_clause",
    "property_pattern_clause",
    "subpattern",
    "list_pattern",
];
const PATTERN_OWNERS: [&str; 3] = [
    SWITCH_SECTION,
    "switch_expression_arm",
    "is_pattern_expression",
];

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["=="],
    not_equal: &["!="],
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::CSharp,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_dotnet,
    return_kinds: &["return_statement"],
    tail_value_kinds: &[],
    else_keyword: Some("else"),
    boolean_type_names: &["bool", "Boolean"],
    negation_prefixes: &["!"],
    built_in_value_types: &[
        "string", "String", "char", "Char", "int", "long", "short", "byte", "uint", "decimal",
        "float", "double", "bool", "Boolean", "object", "Object",
    ],
    parameter_grouping: "Group related parameters into a record, or split the function.",
    null_literals: &["null"],
    null_equality_operators: &["==", "is"],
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
    // C# has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    is_signature,
    kinds: NodeKinds {
        number_literals: &[INTEGER_LITERAL, "real_literal"],
        assignment: Some("variable_declaration"),
        expression_statement: Some("expression_statement"),
        module: Some("compilation_unit"),
        export_statement: None,
        // invariant: an interpolated string has its own node kind and is not a string literal.
        string_literals: &[
            "string_literal",
            "verbatim_string_literal",
            "raw_string_literal",
        ],
        block: Some("block"),
        if_statement: Some(IF_STATEMENT),
        else_clause: None,
        import_statement: Some("using_directive"),
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    subscript_kinds: &["element_access_expression"],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    is_explicit_constant,
    is_default_parameter_value,
    nesting_control_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOREACH_STATEMENT,
        WHILE_STATEMENT,
        DO_STATEMENT,
        "try_statement",
        SWITCH_STATEMENT,
    ],
    decision_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOREACH_STATEMENT,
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
    is_formatted_or_interpolated_string: |_, _| false,
    equality_comparisons: |node, parsed| {
        binary_comparisons(&EQUALITY_OPERATORS, BINARY_EXPRESSION, node, parsed)
    },
    membership_comparisons: |_, _| Vec::new(),
    // decision: the slot child must itself be a pattern node. The result of a switch-expression
    // arm is a direct child of the arm, while a pattern literal is always wrapped.
    case_patterns: CasePatternSyntax {
        wrappers: &PATTERN_WRAPPERS,
        is_pattern_slot: |parent, child, _| {
            PATTERN_OWNERS.contains(&parent.kind_name())
                && PATTERN_WRAPPERS.contains(&child.kind_name())
        },
    },
    key_lookups: None,
    else_if_branches: |_| Vec::new(),
    primitive_type_names: &[
        "bool", "byte", "char", "decimal", "double", "float", "int", "long", "sbyte", "short",
        "string", "uint", "ulong", "ushort",
    ],
    value_type: |stated| stated,
    callback_parameter_types: super::callback_types::csharp,
    distinct_type_advice: "a readonly record struct or enum",
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| {
        condition_of(node, &[IF_STATEMENT, CONDITIONAL_EXPRESSION], "condition")
    },
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &[
        "for_statement",
        "foreach_statement",
        "while_statement",
        "do_statement",
    ],
    // One definition node is one function.
    function_heads: |node| {
        vec![FunctionHead {
            parameters_root: node,
            parameters: node.child_by_field_name("parameters"),
            body: node,
        }]
    },
    guarded_validation,
    typed_parameter,
    return_type,
    variable_reference_kinds: &["identifier", "member_access_expression"],
    is_match_case_literal: |node, _| {
        matches!(node.kind_name(), INTEGER_LITERAL | "character_literal")
    },
    is_boolean_literal: |node, _| node.kind_name() == BOOLEAN_LITERAL,
    is_positional_call_argument,
    is_sole_call_argument: |node| {
        node.parent()
            .is_some_and(|argument| CALL_ARGUMENTS.is_sole(argument))
    },
    boolean_label_advice: "Name it at the call site with a named argument (name: true)",
    validated_type_advice: "returning a readonly record struct with a private constructor and a Parse or TryParse factory",
    constant_advice: "a const or static readonly field",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "an enum",
    branch_chain_name: "if/else if",
    dispatch_advice: "a switch statement or expression",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &["await_expression", "parenthesized_expression"],
    piped_into: |_, _| None,
    result_says_nothing: |_| false,
    member_access_reaches_modules: true,
    builtin_functions: &[
        "string.Format",
        "String.Format",
        "string.Join",
        "String.Join",
        "Console.WriteLine",
        "Console.Write",
        "Math.Max",
        "Math.Min",
        "Math.Round",
        "Math.Pow",
        "Convert.ToInt32",
        "int.Parse",
    ],
    own_receiver_prefixes: &["this."],
    calls_own_methods_by_plain_name: true,
    varying_parameter_kinds: &["=", "params"],
    uncounted_argument_kinds: &[],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: |_| false,
};

/// A delegate, and a method or local function without a body: one of an interface, or an
/// abstract, partial, or extern one.
fn is_signature(node: Node) -> bool {
    match node.kind_name() {
        DELEGATE_DECLARATION => true,
        kind => NAMED_FUNCTION_KINDS.contains(&kind) && node.child_by_field_name("body").is_none(),
    }
}

/// Methods, constructors, local functions, lambdas, and anonymous methods. Each is measured over
/// its `body` field, or over its last named child when the grammar gives the body no field.
fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name) = if NAMED_FUNCTION_KINDS.contains(&node.kind_name()) {
        let name = node
            .child_by_field_name("name")
            .map(|name| parsed.text_of(name));
        (CallableRole::NamedDefinition, name)
    } else if ANONYMOUS_FUNCTION_KINDS.contains(&node.kind_name()) {
        anonymous_binding(node, parsed)
    } else {
        return Vec::new();
    };
    let body = node
        .child_by_field_name("body")
        .or_else(|| named_children(node).last().copied())
        .unwrap_or(node);
    vec![CallableView {
        anchor: node,
        body,
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(node),
        continues: false,
        more_bodies: Vec::new(),
    }]
}

const BOOLEANS: BooleanSyntax = BooleanSyntax {
    expression: BINARY_EXPRESSION,
    and: &["&&"],
    or: &["||"],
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
        FOREACH_STATEMENT,
        WHILE_STATEMENT,
        DO_STATEMENT,
        CATCH_CLAUSE,
        SWITCH_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}

/// Whether a literal is the default value of a parameter: the last child of a parameter that has
/// an `=`.
fn is_default_parameter_value(node: Node) -> bool {
    node.parent()
        .filter(|parameter| parameter.kind_name() == PARAMETER)
        .is_some_and(|parameter| {
            let parts = children(parameter);
            parts.iter().any(|part| part.kind_name() == "=")
                && parts.last().is_some_and(|last| last.id() == node.id())
        })
}

/// Whether a node is an argument of an invocation, passed by position. A named argument
/// (`enabled: true`) has a `name` field and is labelled at the call site.
fn is_positional_call_argument(node: Node) -> bool {
    node.parent()
        .filter(|argument| {
            argument.kind_name() == "argument" && argument.child_by_field_name("name").is_none()
        })
        .is_some_and(|argument| CALL_ARGUMENTS.holds(argument))
}

/// How a call is written. A named argument states its name before `:`.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &["identifier", "member_access_expression", "this"],
    member_kinds: &["member_access_expression"],
    argument: |element, parsed| {
        super::call_syntax::wrapped_argument(element, element.child_by_field_name("name"), parsed)
    },
};

#[cfg(all(test, feature = "csharp"))]
mod tests {
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::opaque_boolean::opaque_boolean;
    use crate::detectors::parameter_count::parameter_count;
    use crate::detectors::test_support::csharp_findings;
    use crate::options::Options;

    fn complexities(source: &str) -> Vec<i64> {
        let mut options = Options::default();
        options.cyclomatic.medium = 0;
        csharp_findings(cyclomatic, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect()
    }

    #[test]
    fn methods_constructors_local_functions_and_lambdas_are_callables() {
        let source = "class C { C() {} void M() { int L() { return 1; } Func<int> f = () => 1; } }";
        assert_eq!(complexities(source), [1, 1, 1, 1]);
    }

    #[test]
    fn a_switch_counts_its_working_sections_and_the_unmatched_path_unless_one_is_the_default() {
        let sections = "case 1: G(); return 1; case 2: G(); return 2;";
        let open =
            format!("class C {{ int M(int x) {{ switch (x) {{ {sections} }} return 0; }} }}");
        let closed = format!(
            "class C {{ int M(int x) {{ switch (x) {{ {sections} default: G(); return 0; }} }} }}"
        );

        assert_eq!(complexities(&open), [3]);
        assert_eq!(complexities(&closed), [3]);
    }

    #[test]
    fn parameters_of_a_list_and_a_bare_lambda_parameter_count() {
        let mut options = Options::default();
        options.parameter_count.medium = 0;
        let counts: Vec<i64> = csharp_findings(
            parameter_count,
            "class C { void M(int a, int b = 2) { Func<int, int> f = x => x; } }",
            &options,
        )
        .iter()
        .map(|finding| finding.number())
        .collect();

        assert_eq!(counts, [2, 1]);
    }

    #[test]
    fn default_values_and_const_fields_are_not_magic_numbers() {
        let source = "class C { const int Limit = 30; int M(int a = 10) { return a * 50; } }";
        let found = csharp_findings(magic_number, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert!(found[0].message.starts_with("Magic number: 50."));
    }

    #[test]
    fn a_positional_boolean_is_opaque_and_a_named_or_sole_one_is_not() {
        let source = "class C { void M() {\n G(1, true);\n G(1, flag: false);\n H(true);\n } }";
        let found = csharp_findings(opaque_boolean, source, &Options::default());

        assert_eq!(
            found.iter().map(|finding| finding.line).collect::<Vec<_>>(),
            [1]
        );
    }
}
