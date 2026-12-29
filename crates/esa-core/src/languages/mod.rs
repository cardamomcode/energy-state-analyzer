//! # Languages
//!
//! Per-grammar knowledge for the detectors. An adapter translates one grammar's node kinds into
//! the facts the shared detectors ask for; it never infers meaning the syntax does not show.

pub mod branch_syntax;
pub mod call_syntax;
pub mod callable_view;
pub mod callback_types;
pub mod cognitive_syntax;
pub mod comparison_syntax;
mod cpp;
mod csharp;
pub mod dispatch_syntax;
mod erlang;
mod fsharp;
mod kotlin;
mod python;
pub mod recovery_syntax;
mod rust;
pub mod standard_library;
pub mod structure;
#[cfg(test)]
pub mod test_support;
mod typescript;
pub mod validation_syntax;

use esa_grammars::{Grammar, Node, NodeKind, ParsedSource};

pub use branch_syntax::condition_of;
pub use call_syntax::{Argument, ArgumentList, CallSite, CallSyntax};
pub use callable_view::CallableView;
pub use dispatch_syntax::{Arm, ArmSyntax, Dispatch};
pub use structure::{
    AnonymousBindingScope, CallableRole, GenericBrackets, ImportInfo, ImportKind,
    SeparateDeclaration, WrittenType,
};

/// A boolean operator: `and` or `or`, however the grammar spells and nests it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperator {
    And,
    Or,
}

/// What a control-flow node adds to cognitive complexity before its bodies are visited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CognitiveIncrement {
    /// One, plus the current nesting level.
    Structural,
    /// One; the node continues an enclosing structure (`elif`, `else`).
    Hybrid,
    /// One; a jump that breaks linear flow.
    Fundamental,
}

/// The cognitive role of a node, normalized across grammars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CognitiveStructure<'tree> {
    /// A control-flow node with its increment and the children that are one level deeper.
    Flow(CognitiveIncrement, Vec<Node<'tree>>),
    /// An anonymous callable: its children are one level deeper and it adds nothing itself.
    Closure,
    /// Parentheses around one expression, transparent to a boolean operator sequence.
    BooleanGroup(Node<'tree>),
}

/// The node kinds of constructs every grammar spells its own way. `None` where a grammar has no
/// such construct.
pub struct NodeKinds {
    /// Every kind that is one numeric literal. Where a grammar wraps a literal in a node for its
    /// type suffix, the wrapper is listed too, and the outermost listed node is the literal.
    pub number_literals: &'static [&'static str],
    pub assignment: Option<&'static str>,
    pub expression_statement: Option<&'static str>,
    /// The root of a file.
    pub module: Option<&'static str>,
    pub export_statement: Option<&'static str>,
    /// Every kind that is one string literal, in each way the language spells one: plain, raw,
    /// verbatim, or with tripled quotes.
    pub string_literals: &'static [&'static str],
    pub block: Option<&'static str>,
    pub if_statement: Option<&'static str>,
    pub else_clause: Option<&'static str>,
    pub import_statement: Option<&'static str>,
    pub import_from_statement: Option<&'static str>,
    /// Further kinds that import, in a grammar with more than two import forms.
    pub additional_import_kinds: &'static [&'static str],
}

/// One direct equality or inequality comparison, with both operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EqualityComparison<'tree> {
    pub left: Node<'tree>,
    pub right: Node<'tree>,
    pub polarity: ComparisonPolarity,
}

/// Whether a comparison tests for equality (`==`) or inequality (`!=`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonPolarity {
    Equal,
    NotEqual,
}

/// One membership test of a value against a literal collection of strings, such as Python's
/// `x in ("a", "b")`, with the strings' contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipComparison<'tree> {
    pub left: Node<'tree>,
    pub values: Vec<String>,
}

/// Where a grammar places literals inside the patterns of a match or switch.
///
/// A literal is a case pattern when its ancestors, climbing only through `wrappers`, reach a node
/// for which `is_pattern_slot(parent, child)` accepts the last climbed child as an arm's pattern.
///
/// invariant: `is_pattern_slot` rejects guards and arm bodies, so a result string never counts as
/// a case pattern.
pub struct CasePatternSyntax {
    pub wrappers: &'static [&'static str],
    pub is_pattern_slot: fn(Node, Node, &ParsedSource) -> bool,
}

/// Where a grammar lets a string name a type ahead of its definition, as in Python's
/// `Union[Node, "Tree[T]"]`.
///
/// A string names a type when its ancestors, climbing only through `wrappers`, reach one of
/// `annotations`, and the subscript that holds it does not hold values.
///
/// invariant: `wrappers` has no call or argument list, so a lookup passed to a call inside an
/// annotation, as in `Annotated[Db, Depends(settings["primary"])]`, stays a key.
pub struct TypeAnnotationSyntax {
    /// Node kinds that hold a type annotation and nothing else.
    pub annotations: &'static [&'static str],
    /// Node kinds that build a type from other types inside an annotation.
    pub wrappers: &'static [&'static str],
    /// Whether a subscript's arguments are values, not types, as in Python's `Literal["raw"]`.
    pub holds_values: fn(Node, &ParsedSource) -> bool,
}

/// The syntax of a grammar in which no string names a type.
pub const NO_TYPE_ANNOTATIONS: TypeAnnotationSyntax = TypeAnnotationSyntax {
    annotations: &[],
    wrappers: &[],
    holds_values: |_, _| false,
};

/// How a grammar spells a method call with arguments, for recognizing `map.get("key")`.
pub struct KeyLookupSyntax {
    pub call: &'static str,
    pub argument_list: &'static str,
    /// The kind that wraps each argument, in a grammar that wraps them.
    pub argument_item: Option<&'static str>,
    /// The name of the method a call invokes on a receiver; `None` for a free function call.
    pub method_name: fn(Node, &ParsedSource) -> Option<String>,
    /// The most arguments a key lookup may have.
    pub max_arguments: usize,
    /// Argument kinds that make a call something other than a plain key lookup.
    pub disqualifying_arguments: &'static [&'static str],
}

/// One logical function inside a definition node. Most grammars have exactly one, the definition
/// node itself; a grammar that merges mutually recursive definitions into one node yields several.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionHead<'tree> {
    /// The node under which this function's parameters and return type are found.
    pub parameters_root: Node<'tree>,
    /// The node that holds this function's own parameters, one child each; `None` for a function
    /// written without a parameter list.
    ///
    /// invariant: never the parameter list of another callable, such as one in the return type
    /// or in the body.
    pub parameters: Option<Node<'tree>>,
    pub body: Node<'tree>,
}

/// A parameter with a type annotation, as spelled in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedParameter {
    pub name: String,
    pub type_name: String,
    /// Whether a call writes this argument in front of the callee and not in the argument list,
    /// as with the `this` parameter of a C# extension method.
    pub is_receiver: bool,
}

/// Whether a boolean literal is `true` or `false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanLiteralPolarity {
    True,
    False,
}

/// What a validator returns once its guard has passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSuccess<'tree> {
    /// A value other than a boolean literal, taken to be the input handed back.
    UnchangedInput(Node<'tree>),
    NoValue,
    /// A boolean literal: a verdict that replaces the checked value.
    BareBoolean(Node<'tree>),
}

/// When returning the checked parameter itself counts as discarding the check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityReturnPolicy {
    /// Only when the parameter is annotated with the function's return type.
    RequireParameterAnnotation,
    /// Also for an untyped parameter, where the adapter has stronger syntax evidence.
    AcceptUntypedParameter,
}

/// A rejecting guard that makes up a function, and what the function returns when it passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuardedValidation<'tree> {
    pub anchor: Node<'tree>,
    pub condition: Node<'tree>,
    pub success: ValidationSuccess<'tree>,
    pub identity_return_policy: IdentityReturnPolicy,
}

/// One handler or cleanup clause: the clause, and the statements of its body without the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryBody<'tree> {
    pub anchor: Node<'tree>,
    pub items: Vec<Node<'tree>>,
    /// Whether the body runs however the protected work ends, as a `finally` does, and not
    /// only when it fails.
    pub is_cleanup: bool,
}

/// One error boundary, such as a `try` statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorHandlingRegion<'tree> {
    /// Where a finding about the protected body is reported.
    pub anchor: Node<'tree>,
    /// The direct statements of the protected body.
    pub protected_items: Vec<Node<'tree>>,
    /// Each handler and cleanup body on its own.
    pub recovery_bodies: Vec<RecoveryBody<'tree>>,
}

/// What the detectors need to know about one grammar.
///
/// decision: a struct of data and plain functions, one static value per grammar — detectors stay
/// free of grammar names, and a grammar that lacks a construct lists nothing for it.
/// invariant: a hook with nothing to report returns `None`, an empty list, or `false`; it never
/// guesses. Hooks that read source text take the parsed source, because node offsets index it.
pub struct LanguageAdapter {
    pub grammar: Grammar,
    /// The imports an import statement makes.
    pub import_info: fn(Node, &ParsedSource) -> Vec<ImportInfo>,
    /// Whether an import in the named file only passes names on to the file's users.
    pub is_re_export: fn(&str, Node, &ParsedSource) -> bool,
    /// Whether an import statement only names types, so compilation erases it.
    pub is_type_only_import: fn(Node) -> bool,
    /// Whether an import source belongs to the language's standard library.
    pub is_standard_library_import: fn(&str) -> bool,
    /// The statement kinds that return from a function.
    pub return_kinds: &'static [&'static str],
    /// The kinds of a plain value that ends a block as its result without a statement of its own,
    /// which an early return stands in for: Rust's `None`, `false`, or a named variable. Empty
    /// where blocks hold statements only.
    pub tail_value_kinds: &'static [&'static str],
    /// The `else` keyword as a token of its own inside a conditional, in a grammar whose
    /// conditionals have no else-clause node. `None` where the grammar has the node.
    pub else_keyword: Option<&'static str>,
    /// How the language spells its boolean type.
    pub boolean_type_names: &'static [&'static str],
    /// How the language spells a negation written in front of an expression: `!` or `not`.
    pub negation_prefixes: &'static [&'static str],
    /// The names of the types every program uses, which say nothing about the domain a function
    /// works on: its strings, numbers, and flags, as the language spells them.
    pub built_in_value_types: &'static [&'static str],
    /// What the parameter-count finding tells the reader to do, as one sentence in the language's
    /// own vocabulary: the type that groups related parameters, and splitting the function.
    /// decision: the advice names one construct per language, not the generic "object", because an
    /// agent acts on the finding as written and a language has an idiomatic grouping to reach for.
    pub parameter_grouping: &'static str,
    /// How the language spells a null literal; empty where it has none.
    pub null_literals: &'static [&'static str],
    /// The operators that test a value for being equal to a null literal, spelled as the grammar's
    /// token: `==`, and `is` where the language has it. Never an inequality.
    pub null_equality_operators: &'static [&'static str],
    /// Whether an import brings every member of its source into scope, so that many imports
    /// from siblings of one parent are a name-resolution risk and not only breadth: an F# `open`.
    pub import_brings_members_into_scope: bool,
    /// How many members one import may name before it is reported, where the language's style
    /// calls for a different bar than the configured one: Kotlin imports one declaration each.
    /// `None` uses the configured bar.
    pub member_import_fan_out_bar: Option<i64>,
    /// Kinds of named modules inside a file, each its own scope for free functions.
    pub module_scope_kinds: &'static [&'static str],
    pub is_class_definition: fn(Node) -> bool,
    pub class_name: fn(Node, &ParsedSource) -> Option<String>,
    /// The base classes of a class definition, as written.
    pub base_class_names: fn(Node, &ParsedSource) -> Vec<String>,
    /// For the class nodes of one file, in order, what the declaration of each class's type
    /// says, where the language writes it apart from the class node. `None` for a class whose
    /// type is not the file's own; no entries at all where a class node holds its own fields.
    pub separate_declarations:
        for<'tree> fn(&[Node<'tree>], &ParsedSource) -> Vec<Option<SeparateDeclaration>>,
    /// Whether a method, given its anchor, has no instance to work on.
    pub is_static_method: fn(Node, &ParsedSource) -> bool,
    pub generic_brackets: GenericBrackets,
    /// Whether a node is test code written inside a production file, such as a Rust inline test
    /// module. Such code is judged as a test file is.
    pub is_inline_test_code: fn(Node, &ParsedSource) -> bool,
    /// Whether a node is itself a module of tests or a test function inside a production file.
    /// The literal rules skip its whole subtree, as they skip a test file.
    pub is_test_scope: fn(Node, &ParsedSource) -> bool,
    /// Whether a node implements a contract that is defined elsewhere and that dictates the
    /// node's form: a Rust `impl Trait for Type`. What such a node holds outside the bodies of
    /// its callables is written because the contract asks for it, not because the author chose
    /// to write it again.
    pub implements_contract: fn(Node) -> bool,
    /// Whether a node declares a callable and gives it no body: a method of an interface or a
    /// trait, an abstract method, an overload, or a prototype. Such a node is a signature from
    /// its first token to its last, and `callable_views` reports no callable for it or one
    /// without a body of its own.
    pub is_signature: fn(Node) -> bool,
    pub kinds: NodeKinds,
    /// Node kinds that index or key into a value; a literal directly inside one is a position, not
    /// a quantity.
    pub subscript_kinds: &'static [&'static str],
    /// Where a string names a type instead of a value.
    pub type_annotations: TypeAnnotationSyntax,
    /// The text of a numeric literal as plain decimal digits where the grammar's spelling allows
    /// it, for example without a type suffix.
    pub numeric_literal_text: fn(Node, &ParsedSource) -> String,
    /// Whether the grammar uses this numeric literal as structure and not as a value.
    pub is_structural_number: fn(Node, &ParsedSource) -> bool,
    /// Whether this node marks everything inside it as a named compile-time constant.
    pub is_explicit_constant: fn(Node, &ParsedSource) -> bool,
    /// Whether this node is the default value of a parameter.
    pub is_default_parameter_value: fn(Node) -> bool,
    /// Node kinds that open one more level of control-flow nesting.
    pub nesting_control_kinds: &'static [&'static str],
    /// Node kinds that are a decision for cyclomatic complexity, boolean operators excluded.
    pub decision_kinds: &'static [&'static str],
    /// The callables this node starts. Most nodes start none.
    pub callable_views: for<'tree> fn(Node<'tree>, &ParsedSource) -> Vec<CallableView<'tree>>,
    /// Whether this node is a named function definition.
    pub is_function_definition: fn(Node) -> bool,
    /// The boolean operator this node applies, when it is one.
    ///
    /// decision: a hook, not a node kind — several grammars use one binary-expression kind for
    /// every infix operator and only the operator token tells `and`/`or` apart.
    pub boolean_operator: fn(Node, &ParsedSource) -> Option<BooleanOperator>,
    /// Whether this node is the `else` of a `try`, which is a decision where other `else`s are not.
    pub is_try_else_clause: fn(Node) -> bool,
    /// The arms of a multi-way decision, and whether an input can match none of them. `None` for
    /// an ordinary two-way decision.
    ///
    /// decision: the adapter describes the arms and the cyclomatic rule counts them, so the
    /// rule for which arms count is written once and not once per language.
    pub dispatch: for<'tree> fn(Node<'tree>, &ParsedSource) -> Option<Dispatch<'tree>>,
    /// The kinds that decide whether the body of an arm is one step.
    pub arm_syntax: ArmSyntax,
    /// Whether an anonymous function is written as a block after a call, so that it reads as
    /// the body of what is called and not as a value passed to it: a Kotlin trailing lambda.
    pub is_trailing_block: fn(Node) -> bool,
    /// The node's cognitive role, when it has one.
    pub cognitive_structure:
        for<'tree> fn(Node<'tree>, &ParsedSource) -> Option<CognitiveStructure<'tree>>,
    /// Whether a string literal is a template: it interpolates values or is the receiver of a
    /// formatting operation.
    pub is_formatted_or_interpolated_string: fn(Node, &ParsedSource) -> bool,
    /// The equality and inequality comparisons this node makes directly. A list, because a chained
    /// comparison such as Python's `a == b != c` is one node holding two.
    pub equality_comparisons:
        for<'tree> fn(Node<'tree>, &ParsedSource) -> Vec<EqualityComparison<'tree>>,
    /// The membership tests against literal string collections this node makes directly.
    pub membership_comparisons:
        for<'tree> fn(Node<'tree>, &ParsedSource) -> Vec<MembershipComparison<'tree>>,
    pub case_patterns: CasePatternSyntax,
    /// `None` in a grammar where no call form is treated as a key lookup.
    pub key_lookups: Option<KeyLookupSyntax>,
    /// The `else if` branches a conditional holds as direct children, in a grammar that has such
    /// branch nodes.
    pub else_if_branches: for<'tree> fn(Node<'tree>) -> Vec<Node<'tree>>,
    /// Type names that are primitives: values with no domain meaning of their own.
    pub primitive_type_names: &'static [&'static str],
    /// A parameter's stated type without what only says how the value is passed, such as a
    /// borrow. The primitive names are looked up by this text, so a borrowed primitive is still
    /// one. The stated text itself where the language has no such spelling.
    pub value_type: fn(&str) -> &str,
    /// The stated parameter types of a function type such as `Callable[[int, int], bool]`, in
    /// order; `None` when the text is not a function type the language's reader can read in full.
    pub callback_parameter_types: fn(&str) -> Option<Vec<String>>,
    /// How the language gives a value a distinct type, as the swap-risk message advises.
    pub distinct_type_advice: &'static str,
    /// Kinds in a parameter list after which parameters can only be passed by name.
    pub keyword_only_boundary_kinds: &'static [&'static str],
    /// The tested expression of a two-way branch: an `if`, an `elif`, or a conditional
    /// expression. Loops and multi-way dispatch are not branches here.
    pub branch_condition: for<'tree> fn(Node<'tree>) -> Option<Node<'tree>>,
    /// The scrutinee variable and string-literal case nodes of a match that dispatches on a
    /// simple variable. Always `None` where equality comparisons already cover the dispatch.
    pub match_string_cases: for<'tree> fn(Node<'tree>) -> Option<(Node<'tree>, Vec<Node<'tree>>)>,
    /// The error boundary a node forms, when it is one.
    pub error_handling_region: for<'tree> fn(Node<'tree>) -> Option<ErrorHandlingRegion<'tree>>,
    /// The kinds that are a loop with a body: `for`, `while`, and what the language has
    /// besides. Empty where the language has no loop statement.
    pub loop_kinds: &'static [&'static str],
    /// The logical functions of a node for which `is_function_definition` holds.
    pub function_heads: for<'tree> fn(Node<'tree>) -> Vec<FunctionHead<'tree>>,
    /// The rejecting guard a function head consists of, when it is a check-only validator.
    pub guarded_validation:
        for<'tree> fn(&FunctionHead<'tree>, &ParsedSource) -> Option<GuardedValidation<'tree>>,
    /// The name and type of a parameter node that has a type annotation.
    pub typed_parameter: fn(Node, &ParsedSource) -> Option<TypedParameter>,
    /// The declared return type of a function, given the node its signature hangs under.
    pub return_type: fn(Node, &ParsedSource) -> Option<String>,
    /// Node kinds that refer to a variable, such as a name or a member access.
    pub variable_reference_kinds: &'static [&'static str],
    /// Whether this node is a literal the language accepts as a match or switch case.
    pub is_match_case_literal: fn(Node, &ParsedSource) -> bool,
    pub is_boolean_literal: fn(Node, &ParsedSource) -> bool,
    /// Whether this node is passed to a call by position, without a name or label at the call site.
    pub is_positional_call_argument: fn(Node) -> bool,
    /// Whether this node, already known to be a call argument, is the call's only argument.
    pub is_sole_call_argument: fn(Node) -> bool,
    /// How this language names a boolean at the call site, as a sentence fragment for a message.
    pub boolean_label_advice: &'static str,
    /// What the parse-dont-validate message advises returning instead of a checked-only result: a
    /// phrase starting with the verb, in the language's own construct. The construct has a
    /// constructor only a parsing function can reach, so the checked property travels with the value.
    pub validated_type_advice: &'static str,
    /// What the magic-number and magic-string messages advise extracting a literal to: a phrase with
    /// its article, in the language's own spelling of a named constant. It ends without punctuation.
    pub constant_advice: &'static str,
    /// What the inversion message advises for several nested conditions that each only guard the main
    /// operation: a phrase in the plural, in the language's own early exit.
    pub guard_clauses_advice: &'static str,
    /// What the inversion message advises for one condition that encloses most of the function: the
    /// singular of `guard_clauses_advice`, with its article.
    pub guard_clause_advice: &'static str,
    /// How the language types a value that is one of a fixed set, as the stringly-typed message
    /// advises: a phrase with its article.
    pub closed_set_advice: &'static str,
    /// What the language calls a chain of conditionals, by its keywords: `if/elif`.
    pub branch_chain_name: &'static str,
    /// The construct that dispatches on one value, as the match-opportunity message advises: a
    /// phrase with its article.
    pub dispatch_advice: &'static str,
    /// The call a node is, when it is one: what is called and what is passed.
    ///
    /// invariant: one call yields one site, at one node. In a grammar that nests a node per
    /// argument, that is the outermost one.
    pub call_site: for<'tree> fn(Node<'tree>, &ParsedSource) -> Option<CallSite<'tree>>,
    /// The kinds that hand a call's result on unchanged, or as the value it stands for:
    /// parentheses, an `await`, a Rust `?`. What is done with such a node is done with the result.
    pub result_passthrough_kinds: &'static [&'static str],
    /// The function a node's value is passed on to by an operator, by the name it is called
    /// by: `g` for the `f x` of an F# `f x |> g`. `None` where the language has no such operator.
    pub piped_into: fn(Node, &ParsedSource) -> Option<String>,
    /// Whether what callers do with the result of a function of this name says nothing about
    /// the function's shape: a constructor, whose result is an object made to be used, or a
    /// function of the language's own collections, which are made to be chained.
    pub result_says_nothing: fn(&str) -> bool,
    /// How a call names the object a method works on, each with the separator after it:
    /// `self.`, `this->`, `Self::`. A call written with one of these is a call of a function
    /// the enclosing type defines, by the name after it.
    pub own_receiver_prefixes: &'static [&'static str],
    /// Whether a method calls another of its type by the plain name, `put(x)`, as in C#, and not
    /// only on the object, `self.put(x)`, as in Python.
    pub calls_own_methods_by_plain_name: bool,
    /// The types a node puts what is written in it inside, the innermost first, where that is not
    /// one class node for one type: a C++ `void Store::put() {}` stands outside the class it
    /// belongs to. `None` where a type is the class node itself; see `is_class_definition`.
    pub types_written_by: Option<fn(Node, &ParsedSource) -> Vec<WrittenType>>,
    /// The name of the method a node defines, where methods are not callables of the other
    /// rules, as in F#. The callables are then functions, never methods of a type. `None` where
    /// a method is a callable like any other.
    pub separate_method_name: Option<fn(Node, &ParsedSource) -> Option<String>>,
    /// Whether an import of every name of a module replaces a function defined before it, as in
    /// Python and F#. In Rust a definition wins over `use other::*`, wherever either is written.
    pub open_import_replaces_definitions: bool,
    /// Whether a callable can take an argument although it writes no parameters: a Kotlin
    /// lambda that may use `it`.
    pub leaves_parameters_unwritten: fn(Node) -> bool,
    /// The kinds, tokens included, that stand before a function's body only when calls of it may
    /// pass different numbers of arguments: a default value, a variable number of parameters.
    /// Where the number of parameters is not the number of arguments, as with an F# tuple, the
    /// kind of the parameters themselves.
    ///
    /// tradeoff: a kind that can also stand there for another reason is listed all the same. The
    /// function's overloads are then not told apart, which is safer than telling them wrong.
    pub varying_parameter_kinds: &'static [&'static str],
    /// The kinds of argument that make the arguments a call site lists differ from those the
    /// function gets: a spread collection, or a Kotlin lambda after the list.
    pub uncounted_argument_kinds: &'static [&'static str],
    /// Whether functions of one name that take different numbers of arguments are different
    /// functions, as in Erlang. A call site then names its callee with the count, `load/2`.
    pub names_by_arity: bool,
    /// The methods without arguments a call site must call on a value because the language asks
    /// for it, by name: a Rust `clone`. They say nothing about the shape of what is called.
    pub dictated_methods: &'static [&'static str],
    /// The functions a call site must pass a value through because the language asks for it,
    /// by the name they are called by: a C++ `std::move`.
    ///
    /// invariant: the two lists are apart, so a method `value.move()` and a function of the
    /// project called `move` are conversions like any other.
    pub dictated_functions: &'static [&'static str],
    /// Whether a function called by this name gives a value its type and converts nothing: a
    /// union case, an enum variant, a tuple struct, or a value class. A typed function asks its
    /// callers for such a value, so writing one says nothing about the shape of the function.
    /// Never true where the language constructs with a keyword or spells conversions the same way.
    pub is_constructor_name: fn(&str) -> bool,
}

/// A grammar field of one kind of node, such as the pattern of a match arm.
pub struct FieldSlot {
    pub parent_kind: &'static str,
    pub field: &'static str,
}

impl FieldSlot {
    /// Whether `child` occupies this field of `parent`. A field may repeat; any of its
    /// occupants qualifies.
    pub fn holds(&self, parent: Node, child: Node) -> bool {
        parent.kind_name() == self.parent_kind
            && parent
                .children_by_field_name(self.field, &mut parent.walk())
                .any(|slot| slot.id() == child.id())
    }
}

/// The adapter for a grammar. Every grammar has one.
pub fn adapter_for(grammar: Grammar) -> &'static LanguageAdapter {
    match grammar {
        Grammar::Python => &python::ADAPTER,
        Grammar::TypeScript => &typescript::ADAPTER,
        Grammar::Tsx => &typescript::TSX_ADAPTER,
        Grammar::Kotlin => &kotlin::ADAPTER,
        Grammar::CSharp => &csharp::ADAPTER,
        Grammar::Cpp => &cpp::ADAPTER,
        Grammar::Erlang => &erlang::ADAPTER,
        Grammar::Rust => &rust::ADAPTER,
        Grammar::FSharp => &fsharp::ADAPTER,
    }
}

#[cfg(test)]
mod advice_tests {
    use super::*;

    /// invariant: every language words each piece of advice its findings carry, in the shape the
    /// message around it expects.
    #[test]
    fn every_language_words_the_validated_type_advice_as_a_returning_phrase() {
        for grammar in Grammar::ALL {
            let advice = adapter_for(grammar).validated_type_advice;
            assert!(advice.starts_with("returning "), "{grammar:?}: {advice}");
        }
    }

    #[test]
    fn every_language_words_the_constant_advice_as_a_phrase_with_its_article() {
        for grammar in Grammar::ALL {
            let advice = adapter_for(grammar).constant_advice;
            assert!(
                advice.starts_with("a ") && !advice.ends_with('.'),
                "{grammar:?}: {advice}"
            );
        }
    }
}
