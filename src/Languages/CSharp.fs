// # CSharp
//
// C# methods, constructors, local functions, lambdas, and anonymous methods expose callable bodies and
// explicit parameters. Error regions preserve catch/finally work, and recognized nullability attributes
// can retain validation evidence. Ordinary and interpolated strings remain distinct syntax categories.
// This adapter implements ../Core/LanguageAdapter.fs and is selected by Registry.fs; all nodes borrow the
// current parsed tree.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.CSharp

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Grammar identity for block nodes, used to recognize syntax without comparing arbitrary source text.
let private blockNodeType = NodeType "block"
/// Grammar identity for try_statement nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private tryStatementNodeType = NodeType "try_statement"
/// Grammar identity for catch_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private catchClauseNodeType = NodeType "catch_clause"
/// Grammar identity for finally_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private finallyClauseNodeType = NodeType "finally_clause"

/// Name C#'s lambda-expression node type.
let private lambdaExpressionNodeType = NodeType "lambda_expression"

/// Name C#'s anonymous-method node type.
let private anonymousMethodNodeType = NodeType "anonymous_method_expression"

/// Name C#'s parenthesized parameter container.
let private parameterListNodeType = NodeType "parameter_list"

/// Keep the existing set of C# named-function forms explicit.
let private namedFunctionNodeTypes =
    Set.ofList
        [
            NodeType "method_declaration"
            NodeType "constructor_declaration"
            NodeType "local_function_statement"
        ]

/// Extract parenthesized or single implicit C# parameters.
let private parametersOf (node: Node) =
    match nodeField "parameters" node with
    | Some parameters when nodeType parameters = NodeType "implicit_parameter" -> [ parameters ]
    | Some parameters ->
        nodeChildren parameters
        |> List.filter (fun child -> nodeType child = NodeType "parameter")
    | None -> []

/// Classify a C# anonymous callable directly assigned to a class field or local.
let private anonymousBinding (node: Node) : CallableRole * string option =
    match nodeParent node with
    | Some declarator when nodeType declarator = NodeType "variable_declarator" ->
        let bindingName = nodeField "name" declarator |> Option.map nodeText

        let isClassMember =
            declarator
            |> nodeParent
            |> Option.bind nodeParent
            |> Option.filter (fun parent -> nodeType parent = NodeType "field_declaration")
            |> Option.bind nodeParent
            |> Option.exists (fun parent -> nodeType parent = NodeType "declaration_list")

        if isClassMember then
            BoundAnonymous ClassMemberBinding, bindingName
        else
            InlineAnonymous, bindingName
    | _ -> InlineAnonymous, None

/// Select the explicit C# body field or final block when the grammar omits that field.
let private callableBody (node: Node) =
    nodeField "body" node
    |> Option.orElseWith (fun () -> nodeNamedChildren node |> List.tryLast)
    |> Option.defaultValue node

/// Normalize C# named functions, lambdas, and anonymous methods into callable views.
let private callableViews (node: Node) : CallableView list =
    if Set.contains (nodeType node) namedFunctionNodeTypes then
        [
            {
                Anchor = node
                Body = callableBody node
                ReturnTypeRoot = node
                Role = NamedDefinition
                BindingName = nodeField "name" node |> Option.map nodeText
                Parameters = parametersOf node
            }
        ]
    elif
        nodeType node = lambdaExpressionNodeType
        || nodeType node = anonymousMethodNodeType
    then
        let role, bindingName = anonymousBinding node

        [
            {
                Anchor = node
                Body = callableBody node
                ReturnTypeRoot = node
                Role = role
                BindingName = bindingName
                Parameters = parametersOf node
            }
        ]
    else
        []

/// Read the named statements inside the recognized body block, falling back to direct named children when
/// no block is present.
let private bodyItems (node: Node) : Node list =
    let children = nodeNamedChildren node

    match children |> List.tryFind (fun child -> nodeType child = blockNodeType) with
    | Some block -> nodeNamedChildren block
    | None -> children

/// Preserve protected work, combined recovery work, and individual handler or cleanup bodies.
let private errorHandlingRegion (node: Node) : ErrorHandlingRegion option =
    if nodeType node <> tryStatementNodeType then
        None
    else
        let children = nodeNamedChildren node

        children
        |> List.tryFind (fun child -> nodeType child = blockNodeType)
        |> Option.map (fun protectedBody ->
            {
                Anchor = node
                ProtectedBody = nodeNamedChildren protectedBody
                ProtectedItems = nodeNamedChildren protectedBody
                RecoveryItems =
                    children
                    |> List.filter (fun child ->
                        nodeType child = catchClauseNodeType || nodeType child = finallyClauseNodeType)
                    |> List.collect bodyItems
                RecoveryBodies =
                    children
                    |> List.filter (fun child ->
                        nodeType child = catchClauseNodeType || nodeType child = finallyClauseNodeType)
                    |> List.map (fun clause ->
                        {
                            Anchor = clause
                            Items = bodyItems clause
                        })
            })

/// Count switch sections and add an implicit unmatched outcome when no section begins with default; non-
/// switch nodes return None.
let private switchBranchCount (node: Node) : int option =
    if nodeType node <> NodeType "switch_statement" then
        None
    else
        let sections =
            nodeNamedChildren node
            |> List.collect nodeNamedChildren
            |> List.filter (fun child -> nodeType child = NodeType "switch_section")

        let hasFallback =
            sections
            |> List.exists (fun section -> (nodeText section).StartsWith("default:", System.StringComparison.Ordinal))

        Some(sections.Length + if hasFallback then 0 else 1)

/// Pattern node types that wrap a C# constant pattern inside switch cases and `is` expressions.
let private patternWrappers =
    [
        NodeType "constant_pattern"
        NodeType "or_pattern"
        NodeType "and_pattern"
        NodeType "negated_pattern"
        NodeType "parenthesized_pattern"
        NodeType "recursive_pattern"
        NodeType "positional_pattern_clause"
        NodeType "property_pattern_clause"
        NodeType "subpattern"
        NodeType "list_pattern"
    ]

/// Place string literals inside switch-statement sections, switch-expression arms, and `is` patterns.
///
/// decision: require the slot child to be a pattern node, because a switch-expression arm's result
/// literal is a direct child of the arm while its pattern literal is always wrapped in constant_pattern.
let private casePatterns =
    {
        Wrappers = patternWrappers
        IsPatternSlot =
            fun parent child ->
                List.contains
                    (nodeType parent)
                    [
                        NodeType "switch_section"
                        NodeType "switch_expression_arm"
                        NodeType "is_pattern_expression"
                    ]
                && List.contains (nodeType child) patternWrappers
    }

/// Read the leading type and name children of a parameter node, returning None for other or incomplete
/// shapes.
let private extractTypedParameter (node: Node) : TypedParameter option =
    if nodeType node <> NodeType "parameter" then
        None
    else
        match nodeNamedChildren node with
        | declaredType :: name :: _ ->
            Some
                {
                    Name = nodeText name
                    Type = nodeText declaredType
                }
        | _ -> None

/// Read the first non-modifier, non-attribute child of a method declaration as its return type; other node
/// kinds return None.
let private extractReturnType (node: Node) : string option =
    if nodeType node <> NodeType "method_declaration" then
        None
    else
        nodeNamedChildren node
        |> List.tryFind (fun child ->
            nodeType child <> NodeType "modifier"
            && nodeType child <> NodeType "attribute_list")
        |> Option.map nodeText

/// Determine whether an attribute is C#'s nullability-flow contract, with or without its suffix
/// or namespace qualification.
let private isNotNullWhenAttribute (node: Node) =
    if nodeType node <> NodeType "attribute" then
        false
    else
        nodeField "name" node
        |> Option.map nodeText
        |> Option.exists (fun name ->
            name = "NotNullWhen"
            || name = "NotNullWhenAttribute"
            || name.EndsWith(".NotNullWhen", System.StringComparison.Ordinal)
            || name.EndsWith(".NotNullWhenAttribute", System.StringComparison.Ordinal))

/// Check that the extracted guard references this specific annotated parameter.
let private conditionReferencesNotNullWhenParameter condition parameter =
    /// Search condition syntax for a reference to the annotated parameter name.
    let rec references name node =
        (nodeType node = NodeType "identifier" && nodeText node = name)
        || (nodeChildren node |> List.exists (references name))

    match nodeField "name" parameter with
    | Some nameNode ->
        nodeNamedChildren parameter
        |> List.filter (fun child -> nodeType child = NodeType "attribute_list")
        |> List.collect nodeNamedChildren
        |> List.exists isNotNullWhenAttribute
        && references (nodeText nameNode) condition
    | None -> false

/// Read textual base types from the declaration's base-list syntax; absent base lists yield no names.
let private baseClassNames (node: Node) : string list =
    nodeChildren node
    |> List.tryFind (fun child -> nodeType child = NodeType "base_list")
    |> Option.map nodeNamedChildren
    |> Option.defaultValue []
    |> List.map nodeText

/// The C# LanguageAdapter for the official tree-sitter-c-sharp v0.23.5 grammar.
///
/// decision: treats methods, constructors, and local functions as function definitions because all
/// three expose a parameter list and body whose complexity affects the surrounding C# program.
/// invariant: interpolated strings stay outside StringLiteral because the grammar represents them as
/// interpolated_string_expression rather than ordinary string_literal nodes.
let cSharpLanguageAdapter: LanguageAdapter =
    {
        Id = "csharp"
        GrammarPath = "grammars/tree-sitter-c-sharp.wasm"
        NodeTypes =
            {
                Block = Some blockNodeType
                Parameters = parameterListNodeType
                IfStatement = Some(NodeType "if_statement")
                ElseClause = None
                ForStatement = Some(NodeType "for_statement")
                WhileStatement = Some(NodeType "while_statement")
                ConditionalExpression = Some(NodeType "conditional_expression")
                Lambda = Some lambdaExpressionNodeType
                ImportStatement = Some(NodeType "using_directive")
                ImportFromStatement = None
                AdditionalImportTypes = []
                ExpressionStatement = Some(NodeType "expression_statement")
                Assignment = Some(NodeType "variable_declaration")
                Module = Some(NodeType "compilation_unit")
                ExportStatement = None
                Comment = Some(NodeType "comment")
                IntegerLiteral = Some(NodeType "integer_literal")
                FloatLiteral = Some(NodeType "real_literal")
                StringLiteral = Some(NodeType "string_literal")
            }
        IsFunctionDefinition = fun node -> Set.contains (nodeType node) namedFunctionNodeTypes
        GetFunctionHeads = fun node -> [ { ParametersRoot = node; Body = node } ]
        GetCallableViews = callableViews
        IsStaticMethod =
            fun node ->
                /// Report whether the callable or a declaration that owns it is marked `static`.
                let rec hasStaticOwner candidate =
                    if nodeChildren candidate |> List.exists (fun child -> nodeText child = "static") then
                        true
                    elif nodeType candidate = NodeType "declaration_list" then
                        false
                    else
                        nodeParent candidate |> Option.exists hasStaticOwner

                hasStaticOwner node
        ParameterChildTypes = [ NodeType "parameter" ]
        DecisionNodeTypes =
            [
                NodeType "if_statement"
                NodeType "for_statement"
                NodeType "foreach_statement"
                NodeType "while_statement"
                NodeType "do_statement"
                NodeType "catch_clause"
                NodeType "conditional_expression"
                NodeType "switch_statement"
            ]
        CyclomaticBranchCount = switchBranchCount
        GetCognitiveStructure =
            CognitiveSyntax.classify
                [
                    NodeType "if_statement"
                    NodeType "for_statement"
                    NodeType "foreach_statement"
                    NodeType "while_statement"
                    NodeType "do_statement"
                    NodeType "catch_clause"
                    NodeType "switch_statement"
                ]
        NestingControlTypes =
            [
                NodeType "if_statement"
                NodeType "for_statement"
                NodeType "foreach_statement"
                NodeType "while_statement"
                NodeType "do_statement"
                NodeType "try_statement"
                NodeType "switch_statement"
            ]
        GetBooleanOperator =
            fun node ->
                if nodeType node <> NodeType "binary_expression" then
                    None
                else
                    nodeChildren node
                    |> List.tryPick (fun child ->
                        match nodeType child with
                        | NodeType "&&" -> Some And
                        | NodeType "||" -> Some Or
                        | _ -> None)
        IsTryElseClause = fun _ -> false
        VariableReferenceNodeTypes = [ NodeType "identifier"; NodeType "member_access_expression" ]
        ExtractTypedParameter = extractTypedParameter
        ExtractReturnType = extractReturnType
        GenericBrackets = { Open = "<"; Close = ">" }
        PrimitiveTypeNames =
            Set.ofList
                [
                    "bool"
                    "byte"
                    "char"
                    "decimal"
                    "double"
                    "float"
                    "int"
                    "long"
                    "sbyte"
                    "short"
                    "string"
                    "uint"
                    "ulong"
                    "ushort"
                ]
        KeywordOnlyBoundaryTypes = []
        GetBranchCondition =
            fun node ->
                if List.contains (nodeType node) [ NodeType "if_statement"; NodeType "conditional_expression" ] then
                    nodeField "condition" node
                else
                    None
        DistinctTypeAdvice = "a readonly record struct or enum"
        BooleanLabelAdvice = "Name it at the call site with a named argument (name: true)"
        GetEqualityComparisons =
            binaryComparisons
                {
                    Equal = [ "==" ]
                    NotEqual = [ "!=" ]
                }
                (NodeType "binary_expression")
        GetMatchStringCases = fun _ -> None
        CasePatterns = casePatterns
        KeyLookups = None
        GetMembershipComparisons = fun _ -> []
        IsMatchCaseLiteral =
            fun node ->
                nodeType node = NodeType "integer_literal"
                || nodeType node = NodeType "character_literal"
        GetElseIfBranches = fun _ -> []
        SubscriptNodeTypes = [ NodeType "element_access_expression" ]
        IsFormattedOrInterpolatedString = fun _ -> false
        IsDefaultParameterValue =
            fun node ->
                match nodeParent node with
                | Some parent when nodeType parent = NodeType "parameter" ->
                    let children = nodeChildren parent

                    List.exists (fun child -> nodeType child = NodeType "=") children
                    && (children
                        |> List.tryLast
                        |> Option.exists (fun last -> nodeId last = nodeId node))
                | _ -> false
        IsStructuralNumber = fun _ -> false
        NumericLiteralText = nodeText
        IsBooleanLiteral = fun node -> nodeType node = NodeType "boolean_literal"
        IsPositionalCallArgument =
            fun node ->
                match nodeParent node with
                // A named argument (`enabled: true`) carries a `name` field and is labeled at the call site.
                | Some argument when
                    nodeType argument = NodeType "argument"
                    && Option.isNone (nodeField "name" argument)
                    ->
                    match nodeParent argument with
                    | Some arguments when nodeType arguments = NodeType "argument_list" ->
                        match nodeParent arguments with
                        | Some invocation -> nodeType invocation = NodeType "invocation_expression"
                        | None -> false
                    | None -> false
                    | _ -> false
                | _ -> false
        IsSoleCallArgument =
            fun node ->
                nodeParent node
                |> Option.bind nodeParent
                |> Option.exists (fun arguments -> List.length (nodeNamedChildren arguments) = 1)
        IsExplicitConstant =
            fun node ->
                nodeType node = NodeType "field_declaration"
                && (nodeChildren node |> List.exists (fun child -> nodeText child = "const"))
        ImportInfo =
            fun node ->
                let source =
                    nodeNamedChildren node
                    |> List.tryLast
                    |> Option.map nodeText
                    |> Option.defaultValue (nodeText node)

                [
                    {
                        Kind = Module
                        Source = source
                        Bindings = []
                    }
                ]
        IsReExport = fun _ _ -> false
        IsTypeOnlyImport = fun _ -> false
        IsStandardLibraryImport = StandardLibrary.isDotNet
        ModuleScopeTypes = []
        IsClassDefinition =
            fun node ->
                nodeType node = NodeType "class_declaration"
                || nodeType node = NodeType "struct_declaration"
                || nodeType node = NodeType "record_declaration"
                || nodeType node = NodeType "interface_declaration"
        GetClassName =
            fun node ->
                nodeChildren node
                |> List.tryFind (fun child -> nodeType child = NodeType "identifier")
                |> Option.map nodeText
        GetBaseClassNames = baseClassNames
        GetErrorHandlingRegion = errorHandlingRegion
        GetFunctionLogicalItems = bodyItems
        GetGuardedValidation =
            ValidationSyntax.extract
                {
                    Containers = [ NodeType "block" ]
                    Conditional = NodeType "if_statement"
                    Rejections = [ NodeType "throw_statement" ]
                    Return = Some(NodeType "return_statement")
                    FailureCalls = []
                    EmptyValues = []
                    IsNonExecutable = fun _ -> false
                    BooleanLiteralValue =
                        fun node ->
                            if nodeType node <> NodeType "boolean_literal" then
                                None
                            else
                                let text = nodeText node

                                if text = "true" then Some LiteralTrue
                                elif text = "false" then Some LiteralFalse
                                else None
                    // decision: a parameter `[NotNullWhen(…)]` annotation carries narrowing across the
                    // call site only for that parameter, so an annotation on an unrelated parameter
                    // cannot hide a discarded guard; constructors remain excluded for the same reason.
                    PreservesCheckedInformation =
                        fun node condition ->
                            nodeType node = NodeType "constructor_declaration"
                            || (condition
                                |> Option.exists (fun guardCondition ->
                                    parametersOf node
                                    |> List.exists (conditionReferencesNotNullWhenParameter guardCondition)))
                }
    }
