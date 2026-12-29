//! # Python
//!
//! Adapter for the `tree-sitter-python` grammar.

mod arms;
mod literals;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::literals::{
    ATTRIBUTE, CALL, IDENTIFIER, STRING, equality_comparisons, is_default_parameter_value,
    is_explicit_constant, is_formatted_or_interpolated_string, membership_comparisons,
};
use self::recovery::error_handling_region;
use self::structure::{
    IMPORT_FROM_STATEMENT, IMPORT_STATEMENT, anonymous_binding, base_class_names, class_name,
    import_info, is_class_definition, is_re_export, is_static_method,
};
use self::validation::{guarded_validation, is_literal_type, return_type, typed_parameter};
use super::cognitive_syntax::{BooleanSyntax, classify};
use super::standard_library::is_python;
use super::structure::{CallableRole, GenericBrackets};
use super::{
    ArgumentList, BooleanOperator, CallableView, CasePatternSyntax, CognitiveStructure,
    FunctionHead, KeyLookupSyntax, LanguageAdapter, NodeKinds,
};
use crate::traversal::{child_of_kind, children, has_token, named_children, nearest_child_of_kind};

const FUNCTION_DEFINITION: &str = "function_definition";
const LAMBDA: &str = "lambda";
const MATCH_STATEMENT: &str = "match_statement";
const CASE_CLAUSE: &str = "case_clause";
const IF_STATEMENT: &str = "if_statement";
const ELIF_CLAUSE: &str = "elif_clause";
const PARAMETERS: &str = "parameters";
const ARGUMENT_LIST: &str = "argument_list";
const SUBSCRIPT: &str = "subscript";
/// How a `case` arm that matches anything is spelled; with one, a `match` has no unmatched path.
const WILDCARD: &str = "_";
const CASE_PATTERN: &str = "case_pattern";
const PARAMETER_KINDS: [&str; 4] = [
    IDENTIFIER,
    "default_parameter",
    "typed_parameter",
    "typed_default_parameter",
];

/// Where the arguments of a call are.
const CALL_ARGUMENTS: ArgumentList = ArgumentList {
    list: ARGUMENT_LIST,
    call: CALL,
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Python,
    import_info,
    is_re_export,
    is_type_only_import: |_| false,
    is_standard_library_import: is_python,
    return_kinds: &["return_statement"],
    tail_value_kinds: &[],
    else_keyword: None,
    boolean_type_names: &["bool"],
    negation_prefixes: &["not"],
    built_in_value_types: &["str", "bytes", "int", "float", "bool", "object"],
    parameter_grouping: "Group related parameters into a frozen dataclass, or split the function.",
    null_literals: &["None"],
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
        open: "[",
        close: "]",
    },
    // Python has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    // decision: a body is never left out here, or a declaration without one names no parameters.
    is_signature: |_| false,
    kinds: NodeKinds {
        number_literals: &["integer", "float"],
        assignment: Some("assignment"),
        expression_statement: Some("expression_statement"),
        module: Some("module"),
        export_statement: None,
        string_literals: &[STRING],
        block: Some("block"),
        if_statement: Some(IF_STATEMENT),
        else_clause: Some("else_clause"),
        import_statement: Some(IMPORT_STATEMENT),
        import_from_statement: Some(IMPORT_FROM_STATEMENT),
        additional_import_kinds: &[],
    },
    subscript_kinds: &[SUBSCRIPT],
    type_annotations: super::TypeAnnotationSyntax {
        annotations: &["type"],
        // A type applied to arguments, a `Callable` parameter list, and a `|` union.
        wrappers: &[SUBSCRIPT, "list", "binary_operator"],
        holds_values: is_literal_type,
    },
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    is_explicit_constant,
    is_default_parameter_value,
    nesting_control_kinds: &[
        IF_STATEMENT,
        "for_statement",
        "while_statement",
        "with_statement",
        "try_statement",
        MATCH_STATEMENT,
    ],
    decision_kinds: &[
        IF_STATEMENT,
        ELIF_CLAUSE,
        "while_statement",
        "for_statement",
        "except_clause",
        "conditional_expression",
        MATCH_STATEMENT,
    ],
    callable_views,
    is_function_definition: |node| node.kind_name() == FUNCTION_DEFINITION,
    boolean_operator,
    is_try_else_clause,
    dispatch: arms::dispatch,
    arm_syntax: arms::ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    is_formatted_or_interpolated_string,
    equality_comparisons,
    membership_comparisons,
    case_patterns: CasePatternSyntax {
        wrappers: &[
            "case_pattern",
            "union_pattern",
            "tuple_pattern",
            "list_pattern",
            "dict_pattern",
            "class_pattern",
            "keyword_pattern",
            "as_pattern",
        ],
        is_pattern_slot: |parent, child, _| {
            parent.kind_name() == CASE_CLAUSE && child.kind_name() == "case_pattern"
        },
    },
    // decision: a second argument is allowed because `d.get(key, default)` is Python's idiomatic
    // defaulted lookup.
    key_lookups: Some(KeyLookupSyntax {
        call: CALL,
        argument_list: ARGUMENT_LIST,
        argument_item: None,
        method_name: |call, parsed| {
            call.child_by_field_name("function")
                .filter(|callee| callee.kind_name() == ATTRIBUTE)
                .and_then(|callee| callee.child_by_field_name("attribute"))
                .map(|name| parsed.text_of(name))
        },
        max_arguments: 2,
        disqualifying_arguments: &["keyword_argument", "list_splat", "dictionary_splat"],
    }),
    else_if_branches: |node| {
        children(node)
            .into_iter()
            .filter(|child| child.kind_name() == ELIF_CLAUSE)
            .collect()
    },
    primitive_type_names: &["str", "int", "float", "bool", "bytes"],
    value_type: |stated| stated,
    callback_parameter_types: super::callback_types::python,
    distinct_type_advice: "NewType or a dataclass",
    keyword_only_boundary_kinds: &["keyword_separator", "list_splat_pattern"],
    branch_condition,
    // Python's `match` on strings is read through its case patterns as equality comparisons.
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &["for_statement", "while_statement"],
    // Python has no merged definitions: one definition node is one function.
    function_heads: |node| {
        vec![FunctionHead {
            parameters_root: node,
            parameters: nearest_child_of_kind(node, PARAMETERS),
            body: node,
        }]
    },
    guarded_validation,
    typed_parameter,
    return_type,
    variable_reference_kinds: &[IDENTIFIER, ATTRIBUTE],
    is_match_case_literal: |node, _| matches!(node.kind_name(), STRING | "integer" | "float"),
    is_boolean_literal: |node, _| matches!(node.kind_name(), "true" | "false"),
    // A keyword argument (`retries=True`) wraps the literal in its own `keyword_argument` node, so
    // a labelled boolean's parent is never the argument list itself.
    is_positional_call_argument: |node| CALL_ARGUMENTS.holds(node),
    is_sole_call_argument: |node| CALL_ARGUMENTS.is_sole(node),
    boolean_label_advice: "Name it at the call site with a keyword argument",
    validated_type_advice: "returning a NewType made only by a parsing function, or a frozen dataclass that checks in __post_init__",
    constant_advice: "a module-level UPPER_CASE constant",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "an Enum or Literal type",
    branch_chain_name: "if/elif",
    dispatch_advice: "a match statement",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &["await", "parenthesized_expression"],
    piped_into: |_, _| None,
    builtin_functions: &[
        "getattr",
        "setattr",
        "hasattr",
        "isinstance",
        "issubclass",
        "open",
        "print",
        "range",
        "round",
        "int",
        "float",
        "str",
        "bytes",
        "len",
        "sorted",
        "enumerate",
        "zip",
        "min",
        "max",
        "sum",
        "divmod",
        "pow",
        "iter",
        "next",
        "map",
        "filter",
        "any",
        "all",
        "format",
        "repr",
        "type",
        "vars",
        "input",
    ],
    result_says_nothing: |name| name == "super" || super::call_syntax::ends_in_type_name(name),
    member_access_reaches_modules: true,
    own_receiver_prefixes: &["self.", "cls."],
    calls_own_methods_by_plain_name: false,
    varying_parameter_kinds: &["=", "list_splat_pattern", "dictionary_splat_pattern"],
    uncounted_argument_kinds: &["list_splat", "dictionary_splat", "generator_expression"],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: |_| false,
};

/// The explicit parameters in the first direct child of `node` with the kind `container`.
///
/// decision: a parameter is an identifier or a default, typed, or typed-default parameter. `self`
/// and `cls` are identifiers and count; `*args`, `**kwargs`, and the `/` and `*` separators do not.
fn parameters_of<'tree>(container: &str, node: Node<'tree>) -> Vec<Node<'tree>> {
    let explicit = |parameters: Node<'tree>| {
        children(parameters)
            .into_iter()
            .filter(|child| PARAMETER_KINDS.contains(&child.kind_name()))
            .collect()
    };
    child_of_kind(node, container)
        .map(explicit)
        .unwrap_or_default()
}

/// Named functions and lambdas, each measured over its `body` field.
fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (container, role, binding_name) = match node.kind_name() {
        FUNCTION_DEFINITION => {
            let name = node
                .child_by_field_name("name")
                .map(|name| parsed.text_of(name));
            (PARAMETERS, CallableRole::NamedDefinition, name)
        }
        // decision: only the named node is a lambda. The grammar gives the `lambda` keyword token
        // the same kind as the expression, and the token is not a callable.
        LAMBDA if node.is_named() => {
            let (role, name) = anonymous_binding(node, parsed);
            ("lambda_parameters", role, name)
        }
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node.child_by_field_name("body").unwrap_or(node),
        return_type_root: node,
        role,
        binding_name,
        parameters: parameters_of(container, node),
        continues: false,
        more_bodies: Vec::new(),
    }]
}

const BOOLEANS: BooleanSyntax = BooleanSyntax {
    expression: "boolean_operator",
    and: &["and"],
    or: &["or"],
};

fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    BOOLEANS.operator_of(node)
}

/// decision: `else_clause` is shared by `if`, `for`, `while`, and `try`, but only a `try`'s else
/// is a decision point, as in ruff's C901.
fn is_try_else_clause(node: Node) -> bool {
    node.kind_name() == "else_clause"
        && node
            .parent()
            .is_some_and(|parent| parent.kind_name() == "try_statement")
}

/// Whether a pattern matches every value: the wildcard `_`, a capture such as `rest`, or an
/// alternative of the two (`1 | _`).
///
/// invariant: a dotted name (`Color.RED`) is a value to compare with, not a capture.
fn is_irrefutable(pattern: Node, parsed: &ParsedSource) -> bool {
    match named_children(pattern).as_slice() {
        [] => parsed.text_of(pattern) == WILDCARD,
        [name] if name.kind_name() == "dotted_name" => named_children(*name).len() == 1,
        [alternatives] if alternatives.kind_name() == "union_pattern" => {
            has_token(*alternatives, WILDCARD)
        }
        _ => false,
    }
}

/// Whether a `case` clause catches whatever the clauses before it did not: one irrefutable
/// pattern and no guard.
///
/// decision: a guarded wildcard (`case _ if ready:`) can fail, so it is not a fallback.
fn is_fallback_case(case: Node, parsed: &ParsedSource) -> bool {
    let patterns: Vec<Node> = named_children(case)
        .into_iter()
        .filter(|part| part.kind_name() == CASE_PATTERN)
        .collect();
    case.child_by_field_name("guard").is_none()
        && matches!(patterns.as_slice(), [only] if is_irrefutable(*only, parsed))
}

fn cognitive_structure<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Option<CognitiveStructure<'tree>> {
    const DECISIONS: [&str; 6] = [
        IF_STATEMENT,
        ELIF_CLAUSE,
        "for_statement",
        "while_statement",
        "except_clause",
        MATCH_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}

/// The tested expression of an `if` statement, an `elif` clause, or a conditional expression.
fn branch_condition(node: Node) -> Option<Node> {
    match node.kind_name() {
        IF_STATEMENT | ELIF_CLAUSE => node.child_by_field_name("condition"),
        // `a if test else b` has no field names; the test is its second named child.
        "conditional_expression" => named_children(node).get(1).copied(),
        _ => None,
    }
}

/// How a call is written. A keyword argument states its name.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &["identifier", ATTRIBUTE],
    member_kinds: &[ATTRIBUTE],
    argument: |element, parsed| {
        let label = element
            .child_by_field_name("name")
            .filter(|_| element.kind_name() == "keyword_argument");
        match label {
            Some(_) => super::call_syntax::wrapped_argument(element, label, parsed),
            None => super::call_syntax::plain_argument(element, parsed),
        }
    },
};
