//! # Kotlin
//!
//! Adapter for the `tree-sitter-kotlin` grammar.
//!
//! The grammar has no node for `else`: the next `if_expression` of an `else if` chain is a direct
//! child of the previous one. The detectors that follow such chains handle that shape themselves.

mod arms;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::recovery::error_handling_region;
use self::structure::{
    PROPERTY_DECLARATION, SOURCE_FILE, anonymous_binding, base_class_names, class_name,
    import_info, is_explicit_constant, is_function_definition, parameter_list,
};
use self::validation::{
    CALL_EXPRESSION, PARAMETER, boolean_literal_polarity, guarded_validation, return_type,
    typed_parameter,
};
use super::cognitive_syntax::{BooleanSyntax, classify};
use super::comparison_syntax::{ComparisonOperators, binary_comparisons};
use super::standard_library::is_kotlin;
use super::structure::{CallableRole, GenericBrackets};
use super::{
    BooleanOperator, CallableView, CasePatternSyntax, CognitiveStructure, FieldSlot, FunctionHead,
    KeyLookupSyntax, LanguageAdapter, NodeKinds,
};
use crate::traversal::{child_of_kind, children, named_children};

/// Where the arguments of a call sit: each argument is wrapped in a `value_argument`, which this
/// list holds. Named through `super`, as an extra import name would pass the member fan-out bar.
const CALL_ARGUMENTS: super::ArgumentList = super::ArgumentList {
    list: VALUE_ARGUMENTS,
    call: CALL_EXPRESSION,
};
const FUNCTION_DECLARATION: &str = "function_declaration";
const FUNCTION_BODY: &str = "function_body";
const LAMBDA_LITERAL: &str = "lambda_literal";
const ANONYMOUS_FUNCTION: &str = "anonymous_function";
const LAMBDA_PARAMETERS: &str = "lambda_parameters";
const FUNCTION_VALUE_PARAMETERS: &str = "function_value_parameters";
const IF_EXPRESSION: &str = "if_expression";
const FOR_STATEMENT: &str = "for_statement";
const WHILE_STATEMENT: &str = "while_statement";
/// A loop that tests its condition after its body. It decides and nests as `while` does.
const DO_WHILE_STATEMENT: &str = "do_while_statement";
const WHEN_EXPRESSION: &str = "when_expression";
const WHEN_ENTRY: &str = "when_entry";
const CATCH_BLOCK: &str = "catch_block";
const BINARY_EXPRESSION: &str = "binary_expression";
const VALUE_ARGUMENTS: &str = "value_arguments";
const VALUE_ARGUMENT: &str = "value_argument";
const NAVIGATION_EXPRESSION: &str = "navigation_expression";
const STRING_LITERAL: &str = "string_literal";
const NUMBER_LITERAL: &str = "number_literal";
const FLOAT_LITERAL: &str = "float_literal";
/// How a `when` entry that matches anything is spelled; with one, a `when` has no unmatched path.
const ELSE: &str = "else";
/// How far before a default value its parameter stands among the parameter list's children: the
/// parameter, then `=`, then the value.
const DEFAULT_VALUE_OFFSET: usize = 2;

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["===", "=="],
    not_equal: &["!==", "!="],
};

/// Kotlin imports one declaration each, so a file names more members before it is reported.
const MEMBER_IMPORT_FAN_OUT_BAR: i64 = 30;

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Kotlin,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_kotlin,
    return_kinds: &["return_expression"],
    tail_value_kinds: &[],
    else_keyword: Some("else"),
    boolean_type_names: &["Boolean"],
    negation_prefixes: &["!"],
    built_in_value_types: &[
        "String", "Char", "Int", "Long", "Short", "Byte", "Float", "Double", "Boolean",
    ],
    parameter_grouping: "Group related parameters into a data class, or split the function.",
    null_literals: &["null"],
    null_equality_operators: &["==", "==="],
    import_brings_members_into_scope: false,
    member_import_fan_out_bar: Some(MEMBER_IMPORT_FAN_OUT_BAR),
    module_scope_kinds: &[],
    is_class_definition: |node| node.kind_name() == "class_declaration",
    class_name,
    base_class_names,
    separate_declarations: |_, _| Vec::new(),
    is_static_method: |_, _| false,
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    // Kotlin has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    // A function of an interface, or an abstract or external one.
    is_signature: |node| {
        node.kind_name() == FUNCTION_DECLARATION && child_of_kind(node, FUNCTION_BODY).is_none()
    },
    kinds: NodeKinds {
        number_literals: &[NUMBER_LITERAL, FLOAT_LITERAL],
        // decision: a property declaration (`val name = value`), not an `assignment`, which is a
        // bare reassignment. The magic-number rule asks whether a literal is the value of a
        // named declaration.
        assignment: Some(PROPERTY_DECLARATION),
        expression_statement: None,
        module: Some(SOURCE_FILE),
        export_statement: None,
        string_literals: &[STRING_LITERAL, "multiline_string_literal"],
        block: Some("block"),
        if_statement: Some(IF_EXPRESSION),
        else_clause: None,
        import_statement: Some("import"),
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    subscript_kinds: &["index_expression"],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    is_explicit_constant,
    is_default_parameter_value,
    // invariant: a multi-way branch is a level, as it is in every other language: what is in
    // one of its cases is indented under it.
    nesting_control_kinds: &[
        IF_EXPRESSION,
        FOR_STATEMENT,
        WHILE_STATEMENT,
        DO_WHILE_STATEMENT,
        "try_expression",
        WHEN_EXPRESSION,
    ],
    decision_kinds: &[
        IF_EXPRESSION,
        FOR_STATEMENT,
        WHILE_STATEMENT,
        DO_WHILE_STATEMENT,
        WHEN_EXPRESSION,
        CATCH_BLOCK,
    ],
    callable_views,
    is_function_definition,
    boolean_operator,
    // A `try` expression has no `else` in this language.
    is_try_else_clause: |_| false,
    dispatch: arms::dispatch,
    arm_syntax: arms::ARM_SYNTAX,
    is_trailing_block: |node| {
        node.parent()
            .is_some_and(|parent| parent.kind_name() == "annotated_lambda")
    },
    cognitive_structure,
    is_formatted_or_interpolated_string: |node, _| {
        children(node)
            .into_iter()
            .any(|part| part.kind_name() == "interpolation")
    },
    equality_comparisons: |node, parsed| {
        binary_comparisons(&EQUALITY_OPERATORS, BINARY_EXPRESSION, node, parsed)
    },
    // `x in listOf(…)` tests against a call, not a literal collection; repeated equality checks
    // still add up.
    membership_comparisons: |_, _| Vec::new(),
    // A `when` with a subject puts each comma-separated alternative in its own `condition` field.
    case_patterns: CasePatternSyntax {
        wrappers: &[],
        is_pattern_slot: |parent, child, _| {
            FieldSlot {
                parent_kind: WHEN_ENTRY,
                field: "condition",
            }
            .holds(parent, child)
        },
    },
    // The grammar has no callee field: a method call's first named child is a navigation
    // expression whose last named child is the method name.
    key_lookups: Some(KeyLookupSyntax {
        call: CALL_EXPRESSION,
        argument_list: VALUE_ARGUMENTS,
        argument_item: Some(VALUE_ARGUMENT),
        method_name: |call, parsed| {
            named_children(call)
                .first()
                .filter(|callee| callee.kind_name() == NAVIGATION_EXPRESSION)
                .and_then(|callee| named_children(*callee).last().copied())
                .map(|name| parsed.text_of(name))
        },
        max_arguments: 1,
        disqualifying_arguments: &[],
    }),
    // There is no flat branch node; see the file comment.
    else_if_branches: |_| Vec::new(),
    primitive_type_names: &[
        "Int", "Long", "Short", "Byte", "Double", "Float", "Boolean", "String", "Char",
    ],
    value_type: |stated| stated,
    // decision: a value class and not a typealias. A typealias is a synonym the compiler sees
    // through, so it would not catch the swapped arguments the finding is about.
    callback_parameter_types: super::callback_types::kotlin,
    distinct_type_advice: "a value class (@JvmInline value class)",
    // Named arguments are optional at every call site; no syntax forces them.
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| super::condition_of(node, &[IF_EXPRESSION], "condition"),
    // A `when` on strings is read through its entry conditions as equality comparisons.
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &["for_statement", "while_statement", "do_while_statement"],
    // One definition node is one function.
    function_heads: |node| {
        vec![FunctionHead {
            parameters_root: node,
            parameters: parameter_list(node),
            body: node,
        }]
    },
    guarded_validation,
    typed_parameter,
    return_type,
    variable_reference_kinds: &["identifier", NAVIGATION_EXPRESSION],
    is_match_case_literal: |node, _| {
        matches!(
            node.kind_name(),
            STRING_LITERAL | NUMBER_LITERAL | FLOAT_LITERAL
        )
    },
    is_boolean_literal: |node, parsed| boolean_literal_polarity(node, parsed).is_some(),
    is_positional_call_argument,
    is_sole_call_argument: |node| {
        node.parent()
            .is_some_and(|argument| CALL_ARGUMENTS.is_sole(argument))
    },
    boolean_label_advice: "Name it at the call site with a named argument",
    validated_type_advice: "returning a value class with a private constructor and a factory that checks",
    constant_advice: "a const val",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "an enum class or a sealed class",
    branch_chain_name: "if/else if",
    dispatch_advice: "a when expression",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &["parenthesized_expression"],
    piped_into: |_, _| None,
    result_says_nothing: super::call_syntax::ends_in_type_name,
    member_access_reaches_modules: true,
    builtin_functions: &[
        "listOf",
        "mutableListOf",
        "setOf",
        "mutableSetOf",
        "mapOf",
        "mutableMapOf",
        "arrayOf",
        "println",
        "print",
        "require",
        "check",
        "error",
        "repeat",
        "maxOf",
        "minOf",
    ],
    own_receiver_prefixes: &["this."],
    calls_own_methods_by_plain_name: true,
    varying_parameter_kinds: &["=", "vararg"],
    uncounted_argument_kinds: &["spread_expression", "annotated_lambda"],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: super::call_syntax::ends_in_type_name,
};

/// The first direct child of `node` with the kind `kind`.
fn first_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    child_of_kind(node, kind)
}

/// The children of the kind `item` in `container`; none without a container.
fn items_of<'tree>(container: Option<Node<'tree>>, item: &str) -> Vec<Node<'tree>> {
    container
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .filter(|child| child.kind_name() == item)
        .collect()
}

/// Function declarations, lambdas and anonymous functions, each measured over the whole node.
///
/// invariant: a lambda's parameters are the ones it declares, in its `lambda_parameters`; the
/// implicit `it` does not count. An anonymous function's are the `parameter` nodes of its own
/// `function_value_parameters`, as in a declaration, found as a direct child: a receiver type
/// (`fun Int.(a: Int)`) sits beside the list, and a function nested in the body is deeper.
fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name, parameters) = match node.kind_name() {
        FUNCTION_DECLARATION => (
            CallableRole::NamedDefinition,
            node.child_by_field_name("name")
                .map(|name| parsed.text_of(name)),
            items_of(first_of_kind(node, FUNCTION_VALUE_PARAMETERS), PARAMETER),
        ),
        LAMBDA_LITERAL => {
            let (role, name) = anonymous_binding(node, parsed);
            let parameters = items_of(
                first_of_kind(node, LAMBDA_PARAMETERS),
                "variable_declaration",
            );
            (role, name, parameters)
        }
        // An anonymous function declares its parameters like a function declaration does.
        ANONYMOUS_FUNCTION => {
            let (role, name) = anonymous_binding(node, parsed);
            let parameters = items_of(first_of_kind(node, FUNCTION_VALUE_PARAMETERS), PARAMETER);
            (role, name, parameters)
        }
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node,
        return_type_root: node,
        role,
        binding_name,
        parameters,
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
    const DECISIONS: [&str; 6] = [
        IF_EXPRESSION,
        FOR_STATEMENT,
        WHILE_STATEMENT,
        WHEN_EXPRESSION,
        CATCH_BLOCK,
        DO_WHILE_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}

/// Whether a literal is the default value of a parameter.
///
/// decision: a default value is not inside its `parameter` node. The parameter list is flat, so
/// the value follows an `=` that follows the parameter, as siblings.
fn is_default_parameter_value(node: Node) -> bool {
    node.parent()
        .filter(|list| list.kind_name() == FUNCTION_VALUE_PARAMETERS)
        .is_some_and(|list| {
            let siblings = children(list);
            siblings
                .iter()
                .position(|sibling| sibling.id() == node.id())
                .filter(|index| *index >= DEFAULT_VALUE_OFFSET)
                .is_some_and(|index| {
                    siblings[index - 1].kind_name() == "="
                        && siblings[index - DEFAULT_VALUE_OFFSET].kind_name() == PARAMETER
                })
        })
}

/// Whether a node is a call argument passed by position.
///
/// decision: every argument is wrapped in a `value_argument`, named or not. A named one starts
/// with its name and `=`, so the node must be the wrapper's first child.
fn is_positional_call_argument(node: Node) -> bool {
    node.parent()
        .filter(|argument| argument.kind_name() == VALUE_ARGUMENT)
        .is_some_and(|argument| {
            CALL_ARGUMENTS.holds(argument)
                && argument
                    .child(0)
                    .is_some_and(|first| first.id() == node.id())
        })
}

/// How a call is written. A named argument states its name before `=`.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &["identifier", "navigation_expression", "this_expression"],
    member_kinds: &["navigation_expression"],
    argument: |element, parsed| {
        let label = named_children(element)
            .first()
            .copied()
            .filter(|_| crate::traversal::has_token(element, "="));
        super::call_syntax::wrapped_argument(element, label, parsed)
    },
};

#[cfg(all(test, feature = "kotlin"))]
mod tests {
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::opaque_boolean::opaque_boolean;
    use crate::detectors::parameter_count::parameter_count;
    use crate::detectors::test_support::kotlin_findings;
    use crate::options::Options;

    fn complexities(source: &str) -> Vec<i64> {
        let mut options = Options::default();
        options.cyclomatic.medium = 0;
        kotlin_findings(cyclomatic, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect()
    }

    #[test]
    fn a_do_while_loop_is_a_decision_and_a_nesting_level_like_a_while_loop() {
        use crate::detectors::nesting::nesting;

        assert_eq!(
            complexities("fun f(n: Int) {\n    var m = n\n    do { m-- } while (m > 0)\n}\n"),
            [2]
        );
        assert_eq!(
            complexities("fun f(n: Int) {\n    var m = n\n    while (m > 0) { m-- }\n}\n"),
            [2]
        );

        let mut options = Options::default();
        options.nesting.medium = 0;
        let source =
            "fun f(n: Int) {\n    var m = n\n    do { if (m > 1) { m-- } } while (m > 0)\n}\n";
        let depths: Vec<i64> = kotlin_findings(nesting, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect();
        assert_eq!(depths, [1]);
    }

    #[test]
    fn a_when_is_a_nesting_level() {
        use crate::detectors::nesting::nesting;

        let mut options = Options::default();
        options.nesting.medium = 0;
        let source = "fun f(k: String, a: Boolean) {\n    when (k) {\n        \"x\" -> if (a) { go() }\n    }\n}\n";
        let depths: Vec<i64> = kotlin_findings(nesting, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect();
        assert_eq!(depths, [1]);
    }

    #[test]
    fn a_function_and_each_lambda_in_it_are_callables() {
        assert_eq!(complexities("fun f() {\n    val g = { 1 }\n}\n"), [1, 1]);
    }

    #[test]
    fn a_when_counts_its_working_entries_and_the_unmatched_path_unless_it_has_an_else() {
        let open = "fun f(x: Int): Int {\n    when (x) {\n        1 -> { g(); return 1 }\n        2 -> { g(); return 2 }\n    }\n    return 0\n}\n";
        let closed = "fun f(x: Int): Int {\n    return when (x) {\n        1 -> { g(); 1 }\n        2 -> { g(); 2 }\n        else -> { g(); 0 }\n    }\n}\n";

        assert_eq!(complexities(open), [3]);
        assert_eq!(complexities(closed), [3]);
    }

    #[test]
    fn declared_parameters_count_and_the_implicit_it_does_not() {
        let mut options = Options::default();
        options.parameter_count.medium = 0;
        let counts: Vec<i64> = kotlin_findings(
            parameter_count,
            "fun f(a: Int, b: Int = 2) {\n    listOf(1).map { it }\n    listOf(1).map { x -> x }\n}\n",
            &options,
        )
        .iter()
        .map(|finding| finding.number())
        .collect();

        assert_eq!(counts, [2, 1]);
    }

    #[test]
    fn default_values_and_const_vals_are_not_magic_numbers() {
        let source = "const val LIMIT = 30\nval size = 40\nfun f(a: Int = 10): Int {\n    return a * 50\n}\n";
        let found = kotlin_findings(magic_number, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert!(found[0].message.starts_with("Magic number: 50."));
    }

    #[test]
    fn a_positional_boolean_is_opaque_and_a_named_or_sole_one_is_not() {
        let source = "fun f() {\n    g(1, true)\n    g(1, flag = false)\n    h(true)\n}\n";
        let found = kotlin_findings(opaque_boolean, source, &Options::default());

        assert_eq!(
            found.iter().map(|finding| finding.line).collect::<Vec<_>>(),
            [1]
        );
    }
}
