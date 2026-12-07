//! # Python
//!
//! Adapter for the `tree-sitter-python` grammar.

mod literals;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, ParsedSource};

use self::literals::{
    ATTRIBUTE, CALL, STRING, equality_comparisons, is_aliased_literal_type,
    is_default_parameter_value, is_formatted_or_interpolated_string, membership_comparisons,
};
use self::recovery::{body_items, error_handling_region};
use self::structure::{
    IMPORT_FROM_STATEMENT, IMPORT_STATEMENT, anonymous_binding, base_class_names, class_name,
    import_info, is_class_definition, is_re_export, is_static_method,
};
use self::validation::{guarded_validation, return_type, typed_parameter};
use super::cognitive_syntax::classify;
use super::standard_library::is_python;
use super::structure::{CallableRole, GenericBrackets};
use super::{
    BooleanOperator, CallableView, CasePatternSyntax, CognitiveStructure, FunctionHead,
    KeyLookupSyntax, LanguageAdapter, NodeKinds,
};
use crate::traversal::{children, has_token, named_children, nearest_child_of_kind};

const FUNCTION_DEFINITION: &str = "function_definition";
const LAMBDA: &str = "lambda";
const MATCH_STATEMENT: &str = "match_statement";
const CASE_CLAUSE: &str = "case_clause";
const IF_STATEMENT: &str = "if_statement";
const ELIF_CLAUSE: &str = "elif_clause";
const PARAMETERS: &str = "parameters";
const ARGUMENT_LIST: &str = "argument_list";
/// How a `case` arm that matches anything is spelled; with one, a `match` has no unmatched path.
const WILDCARD: &str = "_";
const CASE_PATTERN: &str = "case_pattern";
const PARAMETER_KINDS: [&str; 4] = [
    "identifier",
    "default_parameter",
    "typed_parameter",
    "typed_default_parameter",
];

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Python,
    import_info,
    is_re_export,
    is_type_only_import: |_| false,
    is_standard_library_import: is_python,
    module_scope_kinds: &[],
    is_class_definition,
    class_name,
    base_class_names,
    is_static_method,
    generic_brackets: GenericBrackets {
        open: "[",
        close: "]",
    },
    // Python has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_module: |_, _| false,
    kinds: NodeKinds {
        integer_literal: Some("integer"),
        float_literal: Some("float"),
        assignment: Some("assignment"),
        expression_statement: Some("expression_statement"),
        module: Some("module"),
        export_statement: None,
        string_literal: Some(STRING),
        block: Some("block"),
        if_statement: Some(IF_STATEMENT),
        else_clause: Some("else_clause"),
        import_statement: Some(IMPORT_STATEMENT),
        import_from_statement: Some(IMPORT_FROM_STATEMENT),
        additional_import_kinds: &[],
    },
    subscript_kinds: &["subscript"],
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    is_explicit_constant: is_aliased_literal_type,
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
    is_function_definition: |node| node.kind() == FUNCTION_DEFINITION,
    boolean_operator,
    is_try_else_clause,
    cyclomatic_branch_count,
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
            parent.kind() == CASE_CLAUSE && child.kind() == "case_pattern"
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
                .filter(|callee| callee.kind() == ATTRIBUTE)
                .and_then(|callee| callee.child_by_field_name("attribute"))
                .map(|name| parsed.text_of(name))
        },
        max_arguments: 2,
        disqualifying_arguments: &["keyword_argument", "list_splat", "dictionary_splat"],
    }),
    else_if_branches: |node| {
        children(node)
            .into_iter()
            .filter(|child| child.kind() == ELIF_CLAUSE)
            .collect()
    },
    // Python has no merged definitions: one definition node is one function.
    primitive_type_names: &["str", "int", "float", "bool", "bytes"],
    value_type: |stated| stated,
    distinct_type_advice: "NewType or a dataclass",
    keyword_only_boundary_kinds: &["keyword_separator", "list_splat_pattern"],
    branch_condition,
    // Python's `match` on strings is read through its case patterns as equality comparisons.
    match_string_cases: |_| None,
    error_handling_region,
    function_logical_items: body_items,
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
    variable_reference_kinds: &["identifier", ATTRIBUTE],
    is_match_case_literal: |node, _| matches!(node.kind(), STRING | "integer" | "float"),
    is_boolean_literal: |node, _| matches!(node.kind(), "true" | "false"),
    // A keyword argument (`retries=True`) wraps the literal in its own `keyword_argument` node, so
    // a labelled boolean's parent is never the argument list itself.
    is_positional_call_argument: |node| {
        node.parent().is_some_and(|arguments| {
            arguments.kind() == ARGUMENT_LIST
                && arguments.parent().is_some_and(|call| call.kind() == CALL)
        })
    },
    is_sole_call_argument: |node| {
        node.parent()
            .is_some_and(|arguments| arguments.named_child_count() == 1)
    },
    boolean_label_advice: "Name it at the call site with a keyword argument",
};

/// The explicit parameters in the first direct child of `node` with the kind `container`.
///
/// decision: a parameter is an identifier or a default, typed, or typed-default parameter. `self`
/// and `cls` are identifiers and count; `*args`, `**kwargs`, and the `/` and `*` separators do not.
fn parameters_of<'tree>(container: &str, node: Node<'tree>) -> Vec<Node<'tree>> {
    let explicit = |parameters: Node<'tree>| {
        children(parameters)
            .into_iter()
            .filter(|child| PARAMETER_KINDS.contains(&child.kind()))
            .collect()
    };
    children(node)
        .into_iter()
        .find(|child| child.kind() == container)
        .map(explicit)
        .unwrap_or_default()
}

/// Named functions and lambdas, each measured over its `body` field.
fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (container, role, binding_name) = match node.kind() {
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
    }]
}

fn boolean_operator(node: Node, _parsed: &ParsedSource) -> Option<BooleanOperator> {
    if node.kind() != "boolean_operator" {
        return None;
    }
    children(node)
        .into_iter()
        .find_map(|child| match child.kind() {
            "and" => Some(BooleanOperator::And),
            "or" => Some(BooleanOperator::Or),
            _ => None,
        })
}

/// decision: `else_clause` is shared by `if`, `for`, `while`, and `try`, but only a `try`'s else
/// is a decision point, as in ruff's C901.
fn is_try_else_clause(node: Node) -> bool {
    node.kind() == "else_clause"
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == "try_statement")
}

/// Whether a pattern matches every value: the wildcard `_`, a capture such as `rest`, or an
/// alternative of the two (`1 | _`).
///
/// invariant: a dotted name (`Color.RED`) is a value to compare with, not a capture.
fn is_irrefutable(pattern: Node, parsed: &ParsedSource) -> bool {
    match named_children(pattern).as_slice() {
        [] => parsed.text_of(pattern) == WILDCARD,
        [name] if name.kind() == "dotted_name" => named_children(*name).len() == 1,
        [alternatives] if alternatives.kind() == "union_pattern" => {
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
        .filter(|part| part.kind() == CASE_PATTERN)
        .collect();
    case.child_by_field_name("guard").is_none()
        && matches!(patterns.as_slice(), [only] if is_irrefutable(*only, parsed))
}

/// A `match` has one outcome per `case`, plus the unmatched path unless a fallback clause
/// catches it.
///
/// invariant: the fallback is read from each clause's pattern, so a `case _` in a string, a
/// comment, or a nested `match` in a clause's body does not count.
fn cyclomatic_branch_count(node: Node, parsed: &ParsedSource) -> Option<usize> {
    if node.kind() != MATCH_STATEMENT {
        return None;
    }
    let cases: Vec<Node> = named_children(node)
        .into_iter()
        .flat_map(named_children)
        .filter(|child| child.kind() == CASE_CLAUSE)
        .collect();
    let has_fallback = cases.iter().any(|case| is_fallback_case(*case, parsed));
    Some(cases.len() + usize::from(!has_fallback))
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
    match node.kind() {
        IF_STATEMENT | ELIF_CLAUSE => node.child_by_field_name("condition"),
        // `a if test else b` has no field names; the test is its second named child.
        "conditional_expression" => named_children(node).get(1).copied(),
        _ => None,
    }
}
