//! # TypeScript
//!
//! Adapter for the `tree-sitter-typescript` grammars: TypeScript and TSX. The two grammars name
//! their nodes alike, so one adapter serves both and only the grammar differs.

mod arms;
mod recovery;
mod structure;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::recovery::error_handling_region;
use self::structure::{
    anonymous_binding, base_class_names, class_name, import_info, is_class_definition,
    is_function_definition, is_re_export, is_static_method, is_type_only_import,
};
use self::validation::{PARAMETER_KINDS, guarded_validation, return_type, typed_parameter};
use super::cognitive_syntax::{BooleanSyntax, classify};
use super::comparison_syntax::{ComparisonOperators, binary_comparisons};
use super::standard_library::is_node;
use super::structure::{CallableRole, GenericBrackets};
use super::{
    BooleanOperator, CallableView, CasePatternSyntax, CognitiveStructure, FieldSlot, FunctionHead,
    KeyLookupSyntax, LanguageAdapter, NodeKinds,
};
use crate::traversal::{children, named_children};

/// The node that holds a function's parameters.
const FUNCTION_DECLARATION: &str = "function_declaration";
const METHOD_DEFINITION: &str = "method_definition";
const ARROW_FUNCTION: &str = "arrow_function";
const FUNCTION_EXPRESSION: &str = "function_expression";
/// The declarations of a callable without a body: an overload or an ambient function, a method
/// of an interface or an abstract one, and what an interface says of calling or constructing it.
///
/// decision: a function type (`(a: A) => B`) is none. It is a type its author chose to write
/// out, and one written in several places can be given a name.
const SIGNATURE_KINDS: [&str; 5] = [
    "function_signature",
    "method_signature",
    "abstract_method_signature",
    "call_signature",
    "construct_signature",
];
const IF_STATEMENT: &str = "if_statement";
const FOR_STATEMENT: &str = "for_statement";
const FOR_IN_STATEMENT: &str = "for_in_statement";
const WHILE_STATEMENT: &str = "while_statement";
/// A loop that tests its condition after its body. It decides and nests as `while` does.
const DO_STATEMENT: &str = "do_statement";
const CATCH_CLAUSE: &str = "catch_clause";
const TERNARY_EXPRESSION: &str = "ternary_expression";
const SWITCH_STATEMENT: &str = "switch_statement";
const SWITCH_CASE: &str = "switch_case";
const SWITCH_DEFAULT: &str = "switch_default";
const BINARY_EXPRESSION: &str = "binary_expression";
const CALL_EXPRESSION: &str = "call_expression";
const ARGUMENTS: &str = "arguments";
/// Where the arguments of a call sit. Named through `super`: a further name in the import list
/// would put it over the analyzer's member fan-out bar.
const CALL_ARGUMENTS: super::ArgumentList = super::ArgumentList {
    list: ARGUMENTS,
    call: CALL_EXPRESSION,
};
const MEMBER_EXPRESSION: &str = "member_expression";
const NUMBER: &str = "number";
const IDENTIFIER: &str = "identifier";
const IMPORT_STATEMENT: &str = "import_statement";
const EXPORT_STATEMENT: &str = "export_statement";
const PROGRAM: &str = "program";
const COMMENT: &str = "comment";
const STRING: &str = "string";
const TEMPLATE_STRING: &str = "template_string";

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["===", "=="],
    not_equal: &["!==", "!="],
};

/// decision: arrows and function expressions are callables for complexity and parameter
/// analysis. `is_function_definition` covers declarations, methods, and an arrow or function
/// expression that is the value of a `const`/`let`/`var` binding, which is how TypeScript names
/// a function; an unbound one is inline and belongs to the function around it.
/// tradeoff: a class field holding an arrow (`handler = (a: number, b: number) => …`) is also
/// named, but is not a definition here.
const TYPESCRIPT: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::TypeScript,
    import_info,
    is_re_export,
    is_type_only_import,
    is_standard_library_import: is_node,
    return_kinds: &["return_statement"],
    tail_value_kinds: &[],
    else_keyword: None,
    boolean_type_names: &["boolean"],
    negation_prefixes: &["!"],
    built_in_value_types: &[
        "string",
        "String",
        "number",
        "bigint",
        "boolean",
        "Boolean",
        "object",
        "Object",
        "unknown",
        "never",
        "undefined",
        "null",
    ],
    parameter_grouping: "Group related parameters into an interface passed as one object parameter, or split the function.",
    null_literals: &["null"],
    null_equality_operators: &["==", "==="],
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
    // TypeScript has no test code inside production files.
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    is_signature: |node| SIGNATURE_KINDS.contains(&node.kind_name()),
    kinds: NodeKinds {
        // The grammar has one kind for every number.
        number_literals: &[NUMBER],
        assignment: Some("lexical_declaration"),
        expression_statement: Some("expression_statement"),
        module: Some(PROGRAM),
        export_statement: Some(EXPORT_STATEMENT),
        string_literals: &[STRING, TEMPLATE_STRING],
        block: Some("statement_block"),
        if_statement: Some(IF_STATEMENT),
        else_clause: Some("else_clause"),
        import_statement: Some(IMPORT_STATEMENT),
        // `import_statement` covers every import form.
        import_from_statement: None,
        additional_import_kinds: &[],
    },
    subscript_kinds: &["subscript_expression"],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    is_structural_number: |_, _| false,
    // An enum member names its value. `const` only scopes a binding to its block; it does not
    // mark a compile-time constant.
    is_explicit_constant: |node, _| node.kind_name() == "enum_assignment",
    is_default_parameter_value,
    // invariant: a multi-way branch is a level, as it is in every other language: what is in
    // one of its cases is indented under it.
    nesting_control_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOR_IN_STATEMENT,
        WHILE_STATEMENT,
        DO_STATEMENT,
        "try_statement",
        SWITCH_STATEMENT,
    ],
    decision_kinds: &[
        IF_STATEMENT,
        FOR_STATEMENT,
        FOR_IN_STATEMENT,
        WHILE_STATEMENT,
        DO_STATEMENT,
        CATCH_CLAUSE,
        TERNARY_EXPRESSION,
        SWITCH_STATEMENT,
    ],
    callable_views,
    is_function_definition,
    boolean_operator,
    // A `try` statement has no `else` in this language.
    is_try_else_clause: |_| false,
    dispatch: arms::dispatch,
    arm_syntax: arms::ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    // A template literal has its own node kind, so no string literal is interpolated.
    // invariant: a template without a substitution is a string like a quoted one.
    is_formatted_or_interpolated_string: |node, _| {
        named_children(node)
            .into_iter()
            .any(|part| part.kind_name() == "template_substitution")
    },
    equality_comparisons: |node, parsed| {
        binary_comparisons(&EQUALITY_OPERATORS, BINARY_EXPRESSION, node, parsed)
    },
    // `[…].includes(x)` is a call, not a comparison; repeated equality checks still add up.
    membership_comparisons: |_, _| Vec::new(),
    case_patterns: CasePatternSyntax {
        wrappers: &[],
        is_pattern_slot: |parent, child, _| {
            FieldSlot {
                parent_kind: SWITCH_CASE,
                field: "value",
            }
            .holds(parent, child)
        },
    },
    key_lookups: Some(KeyLookupSyntax {
        call: CALL_EXPRESSION,
        argument_list: ARGUMENTS,
        argument_item: None,
        method_name: |call, parsed| {
            call.child_by_field_name("function")
                .filter(|callee| callee.kind_name() == MEMBER_EXPRESSION)
                .and_then(|callee| callee.child_by_field_name("property"))
                .map(|name| parsed.text_of(name))
        },
        max_arguments: 1,
        disqualifying_arguments: &[],
    }),
    // `else if` is an `if` statement nested in an else clause; there is no flat branch node.
    else_if_branches: |_| Vec::new(),
    primitive_type_names: &["string", "number", "boolean"],
    value_type: |stated| stated,
    callback_parameter_types: super::callback_types::typescript,
    distinct_type_advice: "a branded type (a nominal/opaque type with zero runtime overhead)",
    // No syntax forces an argument to be passed by name.
    keyword_only_boundary_kinds: &[],
    branch_condition: |node| {
        super::condition_of(node, &[IF_STATEMENT, TERNARY_EXPRESSION], "condition")
    },
    // A `switch` on strings is read through its case patterns as equality comparisons.
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &[
        "for_statement",
        "for_in_statement",
        "while_statement",
        "do_statement",
    ],
    // One definition node is one function. The parameter list is the node's own: the nearest
    // list below it could belong to a function nested in an arrow with a bare parameter.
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
    variable_reference_kinds: &[IDENTIFIER, MEMBER_EXPRESSION],
    is_match_case_literal: |node, _| matches!(node.kind_name(), STRING | NUMBER),
    is_boolean_literal: |node, _| matches!(node.kind_name(), "true" | "false"),
    // An object-literal field (`{ retries: true }`) wraps the literal in a `pair`, so a labelled
    // boolean's parent is never the argument list itself.
    is_positional_call_argument: |node| CALL_ARGUMENTS.holds(node),
    is_sole_call_argument: |node| CALL_ARGUMENTS.is_sole(node),
    boolean_label_advice: "Name it at the call site with an object-literal field",
    validated_type_advice: "returning a branded type made only by a parsing function",
    constant_advice: "a named const",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "a union of string literals or an enum",
    branch_chain_name: "if/else if",
    dispatch_advice: "a switch statement",
    call_site: |node, parsed| CALLS.site(node, parsed),
    result_passthrough_kinds: &[
        "await_expression",
        "parenthesized_expression",
        "non_null_expression",
    ],
    piped_into: |_, _| None,
    result_says_nothing: super::call_syntax::ends_in_type_name,
    member_access_reaches_modules: true,
    builtin_functions: &[
        "parseInt",
        "parseFloat",
        "Number",
        "String",
        "Boolean",
        "BigInt",
        "isNaN",
        "setTimeout",
        "setInterval",
        "require",
        "JSON.stringify",
        "JSON.parse",
        "Math.max",
        "Math.min",
        "Math.round",
        "Math.pow",
        "Object.assign",
        "Object.keys",
        "Array.from",
        "Number.parseInt",
        "Number.parseFloat",
        "console.log",
        "console.error",
        "console.warn",
    ],
    own_receiver_prefixes: &["this."],
    calls_own_methods_by_plain_name: false,
    varying_parameter_kinds: &["=", "...", "optional_parameter"],
    uncounted_argument_kinds: &["spread_element"],
    names_by_arity: false,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: |_| false,
};

pub static ADAPTER: LanguageAdapter = TYPESCRIPT;

/// decision: TSX is a grammar of its own, so `.ts` files keep angle-bracket type assertions,
/// which the JSX-aware grammar cannot read.
pub static TSX_ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Tsx,
    ..TYPESCRIPT
};

/// The parameters of a callable: the required and optional ones of its parameter list, or the
/// single bare parameter of an arrow function written without parentheses.
///
/// invariant: a rest parameter counts; the grammar reads `...rest` as a required parameter.
fn parameters_of(node: Node) -> Vec<Node> {
    match (
        node.child_by_field_name("parameters"),
        node.child_by_field_name("parameter"),
    ) {
        (Some(list), _) => children(list)
            .into_iter()
            .filter(|child| PARAMETER_KINDS.contains(&child.kind_name()))
            .collect(),
        (None, Some(parameter)) => vec![parameter],
        (None, None) => Vec::new(),
    }
}

/// Function declarations, methods, arrow functions, and function expressions, each measured over
/// its `body` field.
fn callable_views<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Vec<CallableView<'tree>> {
    let (role, binding_name) = match node.kind_name() {
        FUNCTION_DECLARATION | METHOD_DEFINITION => {
            let name = node
                .child_by_field_name("name")
                .map(|name| parsed.text_of(name));
            (CallableRole::NamedDefinition, name)
        }
        ARROW_FUNCTION | FUNCTION_EXPRESSION => anonymous_binding(node, parsed),
        _ => return Vec::new(),
    };
    vec![CallableView {
        anchor: node,
        body: node.child_by_field_name("body").unwrap_or(node),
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
        FOR_IN_STATEMENT,
        WHILE_STATEMENT,
        CATCH_CLAUSE,
        SWITCH_STATEMENT,
        DO_STATEMENT,
    ];
    classify(&DECISIONS, node, parsed)
}

/// Whether a literal is the default value of a parameter: the `value` field of a parameter.
///
/// decision: the field is what is tested, not the parameter's kind. A parameter with a default
/// (`x: number = 1`) is a `required_parameter`; `optional_parameter` is `x?: number`.
fn is_default_parameter_value(node: Node) -> bool {
    node.parent()
        .filter(|parameter| PARAMETER_KINDS.contains(&parameter.kind_name()))
        .and_then(|parameter| parameter.child_by_field_name("value"))
        .is_some_and(|value| value.id() == node.id())
}

/// How a call is written. Every argument is passed by position.
const CALLS: super::CallSyntax = super::CallSyntax {
    arguments: CALL_ARGUMENTS,
    name_kinds: &[IDENTIFIER, MEMBER_EXPRESSION, "property_identifier", "this"],
    member_kinds: &[MEMBER_EXPRESSION],
    argument: super::call_syntax::plain_argument,
};

#[cfg(all(test, feature = "typescript"))]
mod tests {
    use crate::detectors::cyclomatic::cyclomatic;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::parameter_count::parameter_count;
    use crate::detectors::test_support::typescript_findings;
    use crate::options::Options;

    /// Options under which every callable is reported with its cyclomatic complexity.
    fn report_everything() -> Options {
        let mut options = Options::default();
        options.cyclomatic.medium = 0;
        options
    }

    fn complexities(source: &str) -> Vec<i64> {
        typescript_findings(cyclomatic, source, &report_everything())
            .iter()
            .map(|finding| finding.number())
            .collect()
    }

    #[test]
    fn a_do_while_loop_is_a_decision_and_a_nesting_level_like_a_while_loop() {
        use crate::detectors::nesting::nesting;

        assert_eq!(
            complexities("function f(n: number) { do { n--; } while (n > 0); }"),
            complexities("function f(n: number) { while (n > 0) { n--; } }")
        );
        assert_eq!(
            complexities("function f(n: number) { do { n--; } while (n > 0); }"),
            [2]
        );

        let mut options = Options::default();
        options.nesting.medium = 0;
        let source = "function f(n: number) { do { if (n > 1) { n--; } } while (n > 0); }";
        let depths: Vec<i64> = typescript_findings(nesting, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect();
        assert_eq!(depths, [1]);
    }

    #[test]
    fn a_switch_is_a_nesting_level() {
        use crate::detectors::nesting::nesting;

        let mut options = Options::default();
        options.nesting.medium = 0;
        let source =
            "function f(k: string, a: boolean) { switch (k) { case \"x\": if (a) { go(); } } }";
        let depths: Vec<i64> = typescript_findings(nesting, source, &options)
            .iter()
            .map(|finding| finding.number())
            .collect();
        assert_eq!(depths, [1]);
    }

    #[test]
    fn declarations_methods_arrows_and_function_expressions_are_callables() {
        let source =
            "function a() {}\nclass C { m() {} }\nconst b = () => 1;\nconst c = function () {};\n";
        assert_eq!(complexities(source), [1, 1, 1, 1]);
    }

    #[test]
    fn a_switch_counts_its_cases_and_either_its_default_or_the_unmatched_path() {
        let cases = "case 1: g(); return 1; case 2: g(); return 2;";
        assert_eq!(
            complexities(&format!("function f(x) {{ switch (x) {{ {cases} }} }}")),
            [3]
        );
        assert_eq!(
            complexities(&format!(
                "function f(x) {{ switch (x) {{ {cases} default: return 0; }} }}"
            )),
            [3]
        );
    }

    #[test]
    fn boolean_operators_ternaries_loops_and_catch_are_decisions() {
        let source = "function f(a, b) { for (const x of a) { while (b && x || a) {} } try { g(); } catch (e) {} return a ? 1 : 2; }";
        assert_eq!(complexities(source), [7]);
    }

    #[test]
    fn required_optional_rest_and_bare_arrow_parameters_count() {
        let mut options = Options::default();
        options.parameter_count.medium = 0;
        let counts: Vec<i64> = typescript_findings(
            parameter_count,
            "function f(a, b?: number, c = 1, ...rest) {}\nconst g = x => x;\n",
            &options,
        )
        .iter()
        .map(|finding| finding.number())
        .collect();

        assert_eq!(counts, [4, 1]);
    }

    #[test]
    fn a_default_parameter_value_and_a_module_constant_are_not_magic_numbers() {
        let source = "const LIMIT = 30;\nexport const SIZE = 40;\nfunction f(a = 10, b: number = 20) { return a * 50; }\n";
        let found = typescript_findings(magic_number, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert!(found[0].message.starts_with("Magic number: 50."));
    }
}
