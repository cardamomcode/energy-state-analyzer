// # Python
//
// Python named functions and lambdas become callable views; type annotations remain textual evidence.
// PythonAdapterSyntax.fs normalizes membership, imports, and declarative package facades. Formatting,
// keyword-only parameters, and error regions supply language-specific exemptions and boundaries. This
// adapter implements ../Core/LanguageAdapter.fs and is selected by Registry.fs; all nodes borrow the
// current parsed tree.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.Python

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

// The Python LanguageAdapter.
//
// Every hook operates on a raw `Node` (Fable dynamic `obj`) through the TreeSitter typed
// accessors — matching how the TS reads `.type`/`.text`/`.children`/`.parent`/`.id` on `any`
// nodes. The TS guards every read with optional chaining (`node?.x`); that is defensive against a
// null node, but our detectors only ever hand these hooks real nodes reached by traversing from the
// root (or via the null-safe nodeParent accessor), so we read members directly. Deeper navigation
// still uses the null-safe accessors — nodeParent -> option, nodeChildren -> list.

/// Python's node type for a type annotation: `type`, wrapping either a plain identifier or a
/// generic_type.
let private typeAnnotationNodeType = NodeType "type"

/// Python's node type for a parenthesized argument list. The grammar uses the same node for a
/// function call's arguments and for a class's base-class list.
let private argumentListNodeType = NodeType "argument_list"

/// Python's node type for a dotted attribute access (`a.b.C`).
let private attributeNodeType = NodeType "attribute"
/// Grammar identity for identifier nodes, used to recognize syntax without comparing arbitrary source text.
let private identifierNodeType = NodeType "identifier"
/// Grammar identity for typed_default_parameter nodes, used to recognize syntax without comparing arbitrary
/// source text.
let private typedDefaultParameterNodeType = NodeType "typed_default_parameter"
/// Grammar identity for comparison_operator nodes, used to recognize syntax without comparing arbitrary
/// source text.
let private comparisonOperatorNodeType = NodeType "comparison_operator"
/// Grammar identity for call nodes, used to recognize syntax without comparing arbitrary source text.
let private callNodeType = NodeType "call"
/// Grammar identity for and nodes, used to recognize syntax without comparing arbitrary source text.
let private andOperatorNodeType = NodeType "and"
/// Grammar identity for try_statement nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private tryStatementNodeType = NodeType "try_statement"
/// Grammar identity for except_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private exceptClauseNodeType = NodeType "except_clause"
/// Grammar identity for finally_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private finallyClauseNodeType = NodeType "finally_clause"

/// Name an `except*` handler, which the grammar keeps apart from `except`.
let private exceptGroupClauseNodeType = NodeType "except_group_clause"

/// Name a comment, which the grammar makes a named child of the block it stands in.
let private commentNodeType = NodeType "comment"

/// Name Python's named-function node type for callable classification.
let private functionDefinitionNodeType = NodeType "function_definition"

/// Name Python's anonymous-function node type for callable classification.
let private lambdaNodeType = NodeType "lambda"

/// Name the parameter container used by named Python functions.
let private parametersNodeType = NodeType "parameters"

/// Name the parameter container used by Python lambdas.
let private lambdaParametersNodeType = NodeType "lambda_parameters"

/// Keep the existing Python parameter-node contract in one reusable list.
let private parameterChildTypes =
    [
        identifierNodeType
        NodeType "default_parameter"
        NodeType "typed_parameter"
        typedDefaultParameterNodeType
    ]

/// Extract explicit parameters from the supplied Python parameter container.
let private parametersOf containerType (node: Node) =
    nodeChildren node
    |> List.tryFind (fun child -> nodeType child = containerType)
    |> Option.map (fun parameters ->
        nodeChildren parameters
        |> List.filter (fun child -> parameterChildTypes |> List.contains (nodeType child)))
    |> Option.defaultValue []

/// Classify a directly assigned Python lambda without resolving aliases.
let private anonymousBinding (node: Node) : CallableRole * string option =
    match nodeParent node with
    | Some assignment when
        nodeType assignment = NodeType "assignment"
        && (nodeField "right" assignment
            |> Option.exists (fun right -> nodeId right = nodeId node))
        ->
        let name =
            nodeField "left" assignment
            |> Option.filter (fun left -> nodeType left = identifierNodeType)
            |> Option.map nodeText

        let container = assignment |> nodeParent |> Option.bind nodeParent

        match container with
        | Some parent when nodeType parent = NodeType "module" -> BoundAnonymous ModuleBinding, name
        | Some block when
            nodeType block = NodeType "block"
            && (nodeParent block
                |> Option.exists (fun parent -> nodeType parent = NodeType "class_definition"))
            ->
            BoundAnonymous ClassMemberBinding, name
        | _ -> InlineAnonymous, name
    | _ -> InlineAnonymous, None

/// Normalize named functions and lambdas into shared callable views.
let private callableViews (node: Node) : CallableView list =
    match nodeType node with
    | nodeType when nodeType = functionDefinitionNodeType ->
        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = NamedDefinition
                BindingName = nodeField "name" node |> Option.map nodeText
                Parameters = parametersOf parametersNodeType node
            }
        ]
    // decision: only the named node is a lambda. The grammar gives the `lambda` keyword token the
    // same node type as the expression, and the token is not a callable.
    | nodeType when nodeType = lambdaNodeType && nodeIsNamed node ->
        let role, bindingName = anonymousBinding node

        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = role
                BindingName = bindingName
                Parameters = parametersOf lambdaParametersNodeType node
            }
        ]
    | _ -> []

/// Recognize a docstring — a bare string-literal statement — so it is discarded like a comment.
///
/// decision: a docstring is documentation, not executable work. Without this filter the strict
/// guard [+ return] shape breaks on a leading docstring and the verdict flips based on docstring
/// presence (with-docstring clean, without flagged); discarding it anywhere matches the comment
/// treatment in ValidationSyntax.children.
let private isDocstring (node: Node) : bool =
    nodeType node = NodeType "expression_statement"
    && (match nodeNamedChildren node with
        | [ s ] -> nodeType s = NodeType "string"
        | _ -> false)

/// Read the statements among a node's named children.
///
/// decision: a comment is not a statement. Counting it made the error-boundary shares, and so the
/// findings, depend on how much a body is commented.
let private statements (node: Node) : Node list =
    nodeNamedChildren node
    |> List.filter (fun child -> nodeType child <> commentNodeType)

/// Read the statements inside the recognized body block, falling back to the node's own statements when
/// no block is present.
let private bodyItems (node: Node) : Node list =
    match
        nodeNamedChildren node
        |> List.tryFind (fun child -> nodeType child = NodeType "block")
    with
    | Some block -> statements block
    | None -> statements node

/// Recognize the clauses whose bodies are recovery or cleanup work: `except`, `except*`, and `finally`.
/// A `try` statement's `else` clause is neither: it runs only when nothing failed.
let private isRecoveryClause (node: Node) : bool =
    let clause = nodeType node

    clause = exceptClauseNodeType
    || clause = exceptGroupClauseNodeType
    || clause = finallyClauseNodeType

/// Preserve protected work, combined recovery work, and individual handler or cleanup bodies.
let private errorHandlingRegion (node: Node) : ErrorHandlingRegion option =
    if nodeType node <> tryStatementNodeType then
        None
    else
        let children = nodeNamedChildren node

        let protectedItems =
            children
            |> List.tryFind (fun child -> nodeType child = NodeType "block")
            |> Option.map statements

        protectedItems
        |> Option.map (fun protectedItems ->
            {
                Anchor = node
                ProtectedBody = protectedItems
                ProtectedItems = protectedItems
                RecoveryItems = children |> List.filter isRecoveryClause |> List.collect bodyItems
                RecoveryBodies =
                    children
                    |> List.filter isRecoveryClause
                    |> List.map (fun clause ->
                        {
                            Anchor = clause
                            Items = bodyItems clause
                        })
            })

/// Compare node identities to determine whether an expression is the parent's first child.
let private isFirstChild (node: Node) (parent: Node) =
    parent
    |> nodeChildren
    |> List.tryHead
    |> Option.map nodeId
    |> (=) (Some(nodeId node))

/// Recognize an attribute named format whose parent is a call; this is syntactic recognition without symbol
/// resolution.
let private isFormatCall (parent: Node) =
    parent
    |> nodeChildren
    |> List.tryFind (fun child -> nodeType child = identifierNodeType)
    |> Option.exists (fun methodName -> nodeText methodName = "format")
    && (nodeParent parent |> Option.exists (fun call -> nodeType call = callNodeType))

/// Recognize a first-child string used with percent formatting or a format call, so formatted content is
/// excluded from magic-string findings.
let private isFormattedStringParent (node: Node) (parent: Node) =
    let firstChild = isFirstChild node parent

    match nodeType parent with
    | NodeType "binary_operator" ->
        firstChild
        && (parent
            |> nodeChildren
            |> List.exists (fun child -> nodeType child = NodeType "%"))
    | nodeType when nodeType = attributeNodeType -> firstChild && isFormatCall parent
    | _ -> false

/// Python's node type for a subscripted type such as `Literal[4]` or `Annotated[int, Len(8)]`:
/// the type's name as an identifier, followed by a type_parameter holding the bracketed members.
let private genericTypeNodeType = NodeType "generic_type"

/// Python's node type for a `type Name = value` alias statement.
let private typeAliasStatementNodeType = NodeType "type_alias_statement"

/// Whether a node sits anywhere inside a `type` alias statement.
let rec private isInsideTypeAlias (node: Node) : bool =
    match nodeParent node with
    | Some parent -> nodeType parent = typeAliasStatementNodeType || isInsideTypeAlias parent
    | None -> false

/// Recognize a `Literal[...]` type inside a `type` alias statement, so the alias names the
/// literals listed as its members.
// decision: `type Arity4 = Literal[4]` is a constant definition at any depth, because the alias
// names the member. An inline `Literal[4]` annotation stays visible so the detector keeps steering
// literal types toward a named alias.
// decision: only the members of `Literal[...]` are named. Other numbers in an alias value, such as
// the bounds in `type Age = Annotated[int, Field(ge=18)]`, are arguments nothing names, so they
// stay visible.
// decision: the type is recognized by the bare name `Literal`, without symbol resolution. A
// qualified `typing.Literal[4]` parses as a subscript, whose key the detector already exempts.
let private isAliasedLiteralType (node: Node) : bool =
    nodeType node = genericTypeNodeType
    && (node
        |> nodeNamedChildren
        |> List.tryHead
        |> Option.exists (fun name -> nodeType name = identifierNodeType && nodeText name = "Literal"))
    && isInsideTypeAlias node

/// Map Python grammar constructs to the shared detector contracts.
let pythonLanguageAdapter: LanguageAdapter =
    {
        Id = "python"
        GrammarPath = "grammars/tree-sitter-python.wasm"
        NodeTypes =
            {
                Block = Some(NodeType "block")
                Parameters = parametersNodeType
                IfStatement = Some(NodeType "if_statement")
                ElseClause = Some(NodeType "else_clause")
                ForStatement = Some(NodeType "for_statement")
                WhileStatement = Some(NodeType "while_statement")
                ConditionalExpression = Some(NodeType "conditional_expression")
                Lambda = Some lambdaNodeType
                ImportStatement = Some(NodeType "import_statement")
                ImportFromStatement = Some(NodeType "import_from_statement")
                AdditionalImportTypes = []
                ExpressionStatement = Some(NodeType "expression_statement")
                Assignment = Some(NodeType "assignment")
                Module = Some(NodeType "module")
                ExportStatement = None
                Comment = Some(NodeType "comment")
                IntegerLiteral = Some(NodeType "integer")
                FloatLiteral = Some(NodeType "float")
                StringLiteral = Some(NodeType "string")
            }
        IsFunctionDefinition = fun node -> nodeType node = functionDefinitionNodeType
        // Python has no merged-binding shape: one definition node is one function.
        GetFunctionHeads = fun node -> [ { ParametersRoot = node; Body = node } ]
        GetCallableViews = callableViews
        IsStaticMethod =
            fun node ->
                nodeParent node
                |> Option.filter (fun parent -> nodeType parent = NodeType "decorated_definition")
                |> Option.exists (fun decorated ->
                    decorated
                    |> nodeChildren
                    |> List.exists (fun child ->
                        nodeType child = NodeType "decorator" && nodeText child = "@staticmethod"))
        ParameterChildTypes = parameterChildTypes
        DecisionNodeTypes =
            [
                NodeType "if_statement"
                NodeType "elif_clause"
                NodeType "while_statement"
                NodeType "for_statement"
                NodeType "except_clause"
                NodeType "conditional_expression"
                NodeType "match_statement"
            ]
        CyclomaticBranchCount =
            fun node ->
                if nodeType node <> NodeType "match_statement" then
                    None
                else
                    let cases =
                        nodeNamedChildren node
                        |> List.collect nodeNamedChildren
                        |> List.filter (fun child -> nodeType child = NodeType "case_clause")

                    let hasFallback =
                        cases
                        |> List.exists (fun caseClause -> nodeText caseClause |> _.Contains("case _"))

                    Some(cases.Length + if hasFallback then 0 else 1)
        GetCognitiveStructure =
            CognitiveSyntax.classify
                [
                    NodeType "if_statement"
                    NodeType "elif_clause"
                    NodeType "for_statement"
                    NodeType "while_statement"
                    NodeType "except_clause"
                    NodeType "match_statement"
                ]
        NestingControlTypes =
            [
                NodeType "if_statement"
                NodeType "for_statement"
                NodeType "while_statement"
                NodeType "with_statement"
                NodeType "try_statement"
                NodeType "match_statement"
            ]
        GetBooleanOperator =
            fun node ->
                if nodeType node = NodeType "boolean_operator" then
                    nodeChildren node
                    |> List.tryFind (fun c -> nodeType c = andOperatorNodeType || nodeType c = NodeType "or")
                    |> Option.map (fun c -> if nodeType c = andOperatorNodeType then And else Or)
                else
                    None
        // decision: `else_clause` is shared by if/for/while/try in tree-sitter-python, but only a
        // try's else is a real decision point (mirrors ruff's C901: a non-vacuous try-else adds 1).
        // if/for/while's else already scores 0 via DecisionNodeTypes — this predicate exists to avoid
        // conflating try's else with those.
        IsTryElseClause =
            fun node ->
                nodeType node = NodeType "else_clause"
                && (match nodeParent node with
                    | Some p -> nodeType p = NodeType "try_statement"
                    | None -> false)
        VariableReferenceNodeTypes = [ identifierNodeType; attributeNodeType ]
        ExtractTypedParameter =
            fun node ->
                if
                    nodeType node = NodeType "typed_parameter"
                    || nodeType node = typedDefaultParameterNodeType
                then
                    let nameNode =
                        nodeChildren node |> List.tryFind (fun c -> nodeType c = identifierNodeType)

                    let typeNode =
                        nodeChildren node |> List.tryFind (fun c -> nodeType c = typeAnnotationNodeType)

                    Option.map2 (fun n t -> { Name = nodeText n; Type = nodeText t }) nameNode typeNode
                else
                    None
        ExtractReturnType =
            fun node ->
                match nodeChildren node |> List.tryFindIndex (fun c -> nodeType c = NodeType "->") with
                | Some arrowIndex ->
                    let children = nodeChildren node

                    if arrowIndex + 1 < List.length children then
                        let typeNode = children.[arrowIndex + 1]

                        if nodeType typeNode = typeAnnotationNodeType then
                            Some(nodeText typeNode)
                        else
                            None
                    else
                        None
                | None -> None
        GenericBrackets = { Open = "["; Close = "]" }
        PrimitiveTypeNames = Set.ofList [ "str"; "int"; "float"; "bool"; "bytes" ]
        KeywordOnlyBoundaryTypes = [ NodeType "keyword_separator"; NodeType "list_splat_pattern" ]
        // A conditional expression (`a if test else b`) has no field names; its test is the second child.
        GetBranchCondition =
            fun node ->
                match nodeType node with
                | NodeType "if_statement"
                | NodeType "elif_clause" -> nodeField "condition" node
                | NodeType "conditional_expression" -> List.tryItem 1 (nodeNamedChildren node)
                | _ -> None
        DistinctTypeAdvice = "NewType or a dataclass"
        BooleanLabelAdvice = "Name it at the call site with a keyword argument"
        GetEqualityComparisons =
            fun node ->
                if nodeType node = comparisonOperatorNodeType then
                    let children = nodeChildren node

                    children
                    |> List.mapi (fun i c -> i, c)
                    |> List.filter (fun (i, _) -> i >= 1 && i + 1 < List.length children)
                    |> List.choose (fun (i, c) ->
                        comparisonPolarity
                            {
                                Equal = [ "==" ]
                                NotEqual = [ "!=" ]
                            }
                            (nodeText c)
                        |> Option.map (fun polarity ->
                            {
                                Left = children.[i - 1]
                                Right = children.[i + 1]
                                Polarity = polarity
                            }))
                else
                    []
        // Python's match is a `match ... case` statement; its string-case dispatch is already captured by
        // the equality/membership hooks for the if/elif form this detector models — the match form is a
        // documented gap shared with TS/Kotlin/C++ (only F#'s `match` gets the dedicated hook).
        GetMatchStringCases = fun _ -> None
        CasePatterns =
            {
                Wrappers =
                    [
                        NodeType "case_pattern"
                        NodeType "union_pattern"
                        NodeType "tuple_pattern"
                        NodeType "list_pattern"
                        NodeType "dict_pattern"
                        NodeType "class_pattern"
                        NodeType "keyword_pattern"
                        NodeType "as_pattern"
                    ]
                IsPatternSlot =
                    fun parent child ->
                        nodeType parent = NodeType "case_clause"
                        && nodeType child = NodeType "case_pattern"
            }
        // decision: accepts a second argument because `d.get(key, default)` is Python's idiomatic
        // defaulted lookup.
        KeyLookups =
            Some
                {
                    Call = NodeType "call"
                    ArgumentList = NodeType "argument_list"
                    ArgumentItem = None
                    MethodName =
                        fun call ->
                            nodeField "function" call
                            |> Option.filter (fun callee -> nodeType callee = NodeType "attribute")
                            |> Option.bind (nodeField "attribute")
                            |> Option.map nodeText
                    MaxArguments = 2
                    DisqualifyingArguments =
                        [
                            NodeType "keyword_argument"
                            NodeType "list_splat"
                            NodeType "dictionary_splat"
                        ]
                }
        // decision: only Python gets this — TS's equivalent is a `.includes()` call expression (not a
        // comparison node) and F# has no direct construct; both still accumulate distinct literals across
        // separate equality comparisons via GetEqualityComparisons.
        GetMembershipComparisons = PythonAdapterSyntax.membershipComparisons
        IsMatchCaseLiteral =
            fun node ->
                nodeType node = NodeType "string"
                || nodeType node = NodeType "integer"
                || nodeType node = NodeType "float"
        GetElseIfBranches = fun node -> nodeChildren node |> List.filter (fun c -> nodeType c = NodeType "elif_clause")
        SubscriptNodeTypes = [ NodeType "subscript" ]
        // decision: compares node identity by `.id`, not reference equality — web-tree-sitter mints a
        // fresh JS wrapper object on every `.children`/`.parent` access, so two accessors that reach the
        // same underlying tree node are not reference-equal even though `.id` matches.
        IsFormattedOrInterpolatedString =
            fun node ->
                match
                    nodeChildren node
                    |> List.tryFind (fun c -> nodeType c = NodeType "interpolation")
                with
                | Some _ -> true
                | None -> nodeParent node |> Option.exists (isFormattedStringParent node)
        IsDefaultParameterValue =
            fun node ->
                match nodeParent node with
                | Some parent ->
                    let pc = nodeChildren parent

                    (nodeType parent = NodeType "default_parameter"
                     || nodeType parent = typedDefaultParameterNodeType)
                    && List.length pc > 0
                    && nodeId (pc.[List.length pc - 1]) = nodeId node
                | None -> false
        IsStructuralNumber = fun _ -> false
        NumericLiteralText = nodeText
        IsBooleanLiteral = fun node -> nodeType node = NodeType "true" || nodeType node = NodeType "false"
        // A keyword argument (`retries=True`) wraps the literal in its own `keyword_argument` node, so a
        // labeled boolean's parent is never `argument_list` directly.
        IsPositionalCallArgument =
            fun node ->
                match nodeParent node with
                | Some parent ->
                    nodeType parent = argumentListNodeType
                    && (match nodeParent parent with
                        | Some pp -> nodeType pp = callNodeType
                        | None -> false)
                | None -> false
        IsSoleCallArgument =
            fun node ->
                nodeParent node
                |> Option.exists (fun arguments -> List.length (nodeNamedChildren arguments) = 1)
        // Python has no other compile-time-constant marker — module-scope assignment is the remaining
        // signal (see isInConstantContext in MagicNumber.fs).
        IsExplicitConstant = isAliasedLiteralType
        // Preserve `from` bindings separately from module imports: the former expands the local vocabulary,
        // while the latter retains qualified use. A multi-source `import a, b` yields both dependencies.
        ImportInfo = PythonAdapterSyntax.importInfo
        IsReExport = PythonAdapterSyntax.isReExport
        IsTypeOnlyImport = fun _ -> false
        IsStandardLibraryImport = StandardLibrary.isPython
        ModuleScopeTypes = []
        IsClassDefinition = fun node -> nodeType node = NodeType "class_definition"
        GetClassName =
            fun node ->
                nodeChildren node
                |> List.tryFind (fun c -> nodeType c = identifierNodeType)
                |> Option.map nodeText
        // `class Foo(Bar, Baz):` -> ['Bar', 'Baz']; `class Foo(meta=Meta):` skips the keyword_argument
        // (not a base class); `class Foo(pkg.Bar):` -> ['pkg.Bar'] via the attribute node's own text.
        GetBaseClassNames =
            fun node ->
                match nodeChildren node |> List.tryFind (fun c -> nodeType c = argumentListNodeType) with
                | Some argumentList ->
                    argumentList
                    |> nodeChildren
                    |> List.filter (fun c -> nodeType c = identifierNodeType || nodeType c = attributeNodeType)
                    |> List.map nodeText
                | None -> []
        GetErrorHandlingRegion = errorHandlingRegion
        GetFunctionLogicalItems = bodyItems
        GetGuardedValidation =
            ValidationSyntax.extract
                {
                    Containers = [ NodeType "block" ]
                    Conditional = NodeType "if_statement"
                    Rejections = [ NodeType "raise_statement" ]
                    Return = Some(NodeType "return_statement")
                    FailureCalls = []
                    EmptyValues = [ "None" ]
                    IsNonExecutable = isDocstring
                    BooleanLiteralValue =
                        fun node ->
                            if nodeType node = NodeType "true" then Some LiteralTrue
                            elif nodeType node = NodeType "false" then Some LiteralFalse
                            else None
                    // decision: TypeGuard/TypeIs return annotations carry the narrowing across the call
                    // site, so a boolean validator spelled against them is not a plain boolean leak. The
                    // annotation parses as a `type` node that is a direct child of function_definition.
                    PreservesCheckedInformation =
                        fun node _ ->
                            nodeChildren node
                            |> List.exists (fun child ->
                                nodeType child = NodeType "type"
                                && (let text = nodeText child in

                                    text.Contains("TypeGuard[", System.StringComparison.Ordinal)
                                    || text.Contains("TypeIs[", System.StringComparison.Ordinal)))
                }
    }
