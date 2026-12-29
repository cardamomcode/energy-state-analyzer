//! # Erlang
//!
//! Adapter for the `tree-sitter-erlang` grammar.
//!
//! decision: the atoms `true` and `false` are boolean literals by their exact text. Every other
//! atom is a symbolic value, neither a string nor a boolean to the detectors.

mod clauses;
mod control_flow;
mod recovery;
mod validation;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

use self::clauses::{CLAUSE_BODY, FUN_DECL, callable_views, declaration_clause};
use self::control_flow::{
    ARM_SYNTAX, CASE_EXPR, CATCH_CLAUSE, CR_CLAUSE, IF_EXPR, RECEIVE_EXPR, boolean_operator,
    cognitive_structure, dispatch,
};
use self::recovery::{TRY_EXPR, error_handling_region};
use self::validation::guarded_validation;
use super::comparison_syntax::ComparisonOperators;
use super::standard_library::is_erlang;
use super::structure::{GenericBrackets, ImportBinding, ImportInfo, ImportKind};
use super::{
    Argument, ArgumentList, CallSite, CasePatternSyntax, EqualityComparison, FieldSlot,
    FunctionHead, LanguageAdapter, NodeKinds,
};
use crate::traversal::{children, named_children, nearest_child_of_kind};

const ATOM: &str = "atom";
const INTEGER: &str = "integer";
const STRING: &str = "string";
const EXPR_ARGS: &str = "expr_args";
const REMOTE: &str = "remote";
const IMPORT_ATTRIBUTE: &str = "import_attribute";
const INCLUDE: &str = "pp_include";
const INCLUDE_LIB: &str = "pp_include_lib";
const BOOLEAN_ATOMS: [&str; 2] = ["true", "false"];

const EQUALITY_OPERATORS: ComparisonOperators = ComparisonOperators {
    equal: &["==", "=:="],
    not_equal: &["/=", "=/="],
};

/// Where the arguments of a call are.
const CALL_ARGUMENTS: ArgumentList = ArgumentList {
    list: EXPR_ARGS,
    call: "call",
};

pub static ADAPTER: LanguageAdapter = LanguageAdapter {
    grammar: Grammar::Erlang,
    import_info,
    is_re_export: |_, _, _| false,
    is_type_only_import: |_| false,
    is_standard_library_import: is_erlang,
    return_kinds: &[],
    tail_value_kinds: &[],
    else_keyword: None,
    boolean_type_names: &["boolean"],
    negation_prefixes: &["not"],
    built_in_value_types: &["string", "binary", "integer", "float", "number", "boolean"],
    parameter_grouping: "Group related parameters into a record or a map, or split the function.",
    null_literals: &[],
    null_equality_operators: &[],
    import_brings_members_into_scope: false,
    member_import_fan_out_bar: None,
    module_scope_kinds: &[],
    // Erlang has no classes.
    is_class_definition: |_| false,
    class_name: |_, _| None,
    base_class_names: |_, _| Vec::new(),
    separate_declarations: |_, _| Vec::new(),
    is_static_method: |_, _| false,
    generic_brackets: GenericBrackets {
        open: "<",
        close: ">",
    },
    is_inline_test_code: |_, _| false,
    is_test_scope: |_, _| false,
    implements_contract: |_| false,
    // decision: a body is never left out here, or a declaration without one names no parameters.
    is_signature: |_| false,
    kinds: NodeKinds {
        number_literals: &[INTEGER, "float"],
        assignment: Some("match_expr"),
        expression_statement: None,
        module: Some("source_file"),
        export_statement: None,
        string_literals: &[STRING],
        block: Some(CLAUSE_BODY),
        // decision: an `if` is a clause dispatch, so the detectors that read an if/else tree do
        // not apply. Complexity and nesting see it through the control-flow hooks.
        if_statement: None,
        else_clause: None,
        import_statement: Some(IMPORT_ATTRIBUTE),
        import_from_statement: Some(INCLUDE),
        additional_import_kinds: &[INCLUDE_LIB],
    },
    subscript_kinds: &[],
    type_annotations: super::NO_TYPE_ANNOTATIONS,
    numeric_literal_text: |node, parsed| parsed.text_of(node),
    // The number of a `name/arity` reference is part of the name.
    is_structural_number: |node, _| {
        node.parent()
            .is_some_and(|parent| parent.kind_name() == "arity")
    },
    is_explicit_constant: |node, _| node.kind_name() == "pp_define",
    is_default_parameter_value: |_| false,
    nesting_control_kinds: &[CASE_EXPR, IF_EXPR, RECEIVE_EXPR, TRY_EXPR],
    decision_kinds: &[CASE_EXPR, IF_EXPR, RECEIVE_EXPR, CATCH_CLAUSE],
    callable_views,
    is_function_definition: |node| node.kind_name() == FUN_DECL,
    boolean_operator,
    is_try_else_clause: |_| false,
    dispatch,
    arm_syntax: ARM_SYNTAX,
    is_trailing_block: |_| false,
    cognitive_structure,
    is_formatted_or_interpolated_string: |_, _| false,
    equality_comparisons,
    membership_comparisons: |_, _| Vec::new(),
    case_patterns: CasePatternSyntax {
        wrappers: &["tuple", "list"],
        is_pattern_slot: |parent, child, _| {
            FieldSlot {
                parent_kind: CR_CLAUSE,
                field: "pat",
            }
            .holds(parent, child)
        },
    },
    key_lookups: None,
    else_if_branches: |_| Vec::new(),
    // Parameters carry no static types, so none is primitive and none is a boolean flag.
    primitive_type_names: &[],
    value_type: |stated| stated,
    callback_parameter_types: |_| None,
    distinct_type_advice: "a tagged tuple or record",
    keyword_only_boundary_kinds: &[],
    branch_condition: |_| None,
    match_string_cases: |_| None,
    error_handling_region,
    loop_kinds: &[],
    function_heads: |node| {
        declaration_clause(node)
            .map(|clause| FunctionHead {
                parameters_root: clause,
                parameters: nearest_child_of_kind(clause, EXPR_ARGS),
                body: clause,
            })
            .into_iter()
            .collect()
    },
    guarded_validation,
    typed_parameter: |_, _| None,
    return_type: |_, _| None,
    variable_reference_kinds: &["var"],
    is_match_case_literal: |node, _| matches!(node.kind_name(), ATOM | INTEGER),
    is_boolean_literal: |node, parsed| {
        node.kind_name() == ATOM && BOOLEAN_ATOMS.contains(&parsed.text_of(node).as_str())
    },
    is_positional_call_argument: |node| CALL_ARGUMENTS.holds(node),
    is_sole_call_argument: |node| CALL_ARGUMENTS.is_sole(node),
    boolean_label_advice: "Erlang has no named arguments, so bind it to a named variable or macro",
    validated_type_advice: "returning an opaque type built only by a parsing function",
    constant_advice: "a -define macro",
    guard_clauses_advice: "guard clauses",
    guard_clause_advice: "a guard clause",
    closed_set_advice: "atoms named in a type specification",
    branch_chain_name: "if",
    dispatch_advice: "a case expression",
    call_site,
    result_passthrough_kinds: &[],
    piped_into: |_, _| None,
    result_says_nothing: |_| false,
    member_access_reaches_modules: false,
    builtin_functions: &[
        "element",
        "setelement",
        "hd",
        "tl",
        "length",
        "error",
        "throw",
        "exit",
        "erlang:element",
        "erlang:setelement",
        "erlang:error",
        "io:format",
        "io_lib:format",
        "lists:keyfind",
        "proplists:get_value",
        "maps:get",
    ],
    own_receiver_prefixes: &[],
    calls_own_methods_by_plain_name: false,
    varying_parameter_kinds: &[],
    uncounted_argument_kinds: &[],
    names_by_arity: true,
    dictated_methods: &[],
    dictated_functions: &[],
    is_constructor_name: |_| false,
};

/// The comparison a binary expression makes, between its `lhs` and `rhs` fields.
///
/// invariant: `=` is a pattern match, not an equality, and yields nothing.
fn equality_comparisons<'tree>(
    node: Node<'tree>,
    parsed: &ParsedSource,
) -> Vec<EqualityComparison<'tree>> {
    if node.kind_name() != "binary_op_expr" {
        return Vec::new();
    }
    let polarity = children(node)
        .into_iter()
        .find_map(|child| EQUALITY_OPERATORS.polarity(&parsed.text_of(child)));
    match (
        node.child_by_field_name("lhs"),
        node.child_by_field_name("rhs"),
        polarity,
    ) {
        (Some(left), Some(right), Some(polarity)) => vec![EqualityComparison {
            left,
            right,
            polarity,
        }],
        _ => Vec::new(),
    }
}

/// What an attribute brings in. An `-import` names a module and the functions taken from it. An
/// `-include` or `-include_lib` names a header, one per string, without its quotes.
fn import_info(node: Node, parsed: &ParsedSource) -> Vec<ImportInfo> {
    match node.kind_name() {
        IMPORT_ATTRIBUTE => {
            let bindings = named_children(node)
                .into_iter()
                .filter(|child| child.kind_name() == "fa")
                .filter_map(|item| item.child_by_field_name("fun"))
                .map(|name| {
                    let name = parsed.text_of(name);
                    ImportBinding {
                        imported_name: name.clone(),
                        local_name: name,
                        supplier: None,
                    }
                })
                .collect();
            node.child_by_field_name("module")
                .map(|module| ImportInfo {
                    kind: ImportKind::Module,
                    source: parsed.text_of(module),
                    bindings,
                })
                .into_iter()
                .collect()
        }
        INCLUDE | INCLUDE_LIB => named_children(node)
            .into_iter()
            .filter(|child| child.kind_name() == STRING)
            .map(|path| ImportInfo {
                kind: ImportKind::Header,
                source: parsed.text_of(path).trim_matches('"').to_owned(),
                bindings: Vec::new(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The call a node is: a function named by an atom and its number of arguments, in this
/// module, `load/2`, or in another one, `distributions:load/2`.
///
/// decision: the number of arguments is part of the name, since `load/1` and `load/2` are two
/// functions.
/// invariant: a call in another module is one site, at the node that holds the module and the
/// call. A call through a variable or a computed module has no name.
fn call_site<'tree>(node: Node<'tree>, parsed: &ParsedSource) -> Option<CallSite<'tree>> {
    let is_remote_call = |call: Node| {
        call.parent().is_some_and(|remote| {
            remote.kind_name() == REMOTE && remote.child_by_field_name("fun") == Some(call)
        })
    };
    let (call, module) = match node.kind_name() {
        REMOTE => (
            node.child_by_field_name("fun")
                .filter(|call| call.kind_name() == CALL_ARGUMENTS.call)?,
            Some(node.child_by_field_name("module")?.named_child(0)?),
        ),
        kind if kind == CALL_ARGUMENTS.call && !is_remote_call(node) => (node, None),
        _ => return None,
    };
    let arguments: Vec<Argument> = call
        .child_by_field_name("args")
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .map(Argument::positional)
        .collect();
    let atom = |name: Node| (name.kind_name() == ATOM).then(|| parsed.text_of(name));
    let function = atom(call.child_by_field_name("expr")?);
    let name = match module {
        None => function,
        Some(module) => atom(module)
            .zip(function)
            .map(|(module, function)| format!("{module}:{function}")),
    }
    .map(|name| format!("{name}/{}", arguments.len()));
    Some(CallSite {
        name,
        method: None,
        receiver: None,
        arguments,
    })
}

#[cfg(all(test, feature = "erlang"))]
mod tests {
    use esa_grammars::{Grammar, ParsedSource};

    use super::*;
    use crate::detectors::magic_number::magic_number;
    use crate::detectors::opaque_boolean::opaque_boolean;
    use crate::detectors::test_support::erlang_findings;
    use crate::options::Options;
    use crate::traversal::{Step, walk};

    /// Every import of a source, as `kind source [names]`.
    fn imports(source: &str) -> Vec<String> {
        let parsed = ParsedSource::parse(Grammar::Erlang, source).unwrap();
        walk(parsed.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node) => Some(import_info(node, &parsed)),
                Step::Leave(_) => None,
            })
            .flatten()
            .map(|info| {
                let names: Vec<String> = info
                    .bindings
                    .into_iter()
                    .map(|binding| binding.local_name)
                    .collect();
                format!("{:?} {} {names:?}", info.kind, info.source)
            })
            .collect()
    }

    #[test]
    fn an_import_names_its_functions_and_an_include_is_a_header() {
        let source = "-module(m).\n-import(lists, [map/2, foldl/3]).\n-include(\"records.hrl\").\n-include_lib(\"kernel/include/file.hrl\").\n";
        assert_eq!(
            imports(source),
            [
                "Module lists [\"map\", \"foldl\"]",
                "Header records.hrl []",
                "Header kernel/include/file.hrl []"
            ]
        );
    }

    #[test]
    fn equality_operators_compare_and_a_pattern_match_does_not() {
        let parsed =
            ParsedSource::parse(Grammar::Erlang, "f(A, B) -> C = A, A =:= B, A /= C.").unwrap();
        let found: Vec<String> = walk(parsed.tree().root_node())
            .filter_map(|step| match step {
                Step::Enter(node) => Some(equality_comparisons(node, &parsed)),
                Step::Leave(_) => None,
            })
            .flatten()
            .map(|comparison| {
                format!(
                    "{} {:?} {}",
                    parsed.text_of(comparison.left),
                    comparison.polarity,
                    parsed.text_of(comparison.right)
                )
            })
            .collect();

        assert_eq!(found, ["A Equal B", "A NotEqual C"]);
    }

    #[test]
    fn an_arity_and_a_macro_definition_are_not_magic_numbers() {
        let source = "-module(m).\n-export([f/7]).\n-define(LIMIT, 30).\nf(X) -> G = fun lists:map/2, X * 50.\n";
        let found = erlang_findings(magic_number, source, &Options::default());

        assert_eq!(found.len(), 1);
        assert!(found[0].message.starts_with("Magic number: 50."));
    }

    #[test]
    fn a_boolean_atom_among_several_call_arguments_is_opaque() {
        let source = "f() ->\n    g(1, true),\n    h(false),\n    g(1, other).\n";
        let found = erlang_findings(opaque_boolean, source, &Options::default());

        assert_eq!(
            found.iter().map(|finding| finding.line).collect::<Vec<_>>(),
            [1]
        );
    }
}
