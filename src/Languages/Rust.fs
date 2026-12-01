// # Rust
//
// Rust functions, methods, and closures expose explicit parameters while receivers remain outside caller-
// argument counts. Match arms, numeric suffixes, use trees, and validation carriers have dedicated
// normalization. RustImports.fs, RustPatterns.fs, and RustValidation.fs own those larger syntax
// boundaries; no compiler type resolution is performed. This adapter implements ../Core/LanguageAdapter.fs
// and is selected by Registry.fs; all nodes borrow the current parsed tree.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.Rust

open System.Text.RegularExpressions
open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Wrap a Rust grammar kind as NodeType for comparisons in adapter helpers.
let private kind name = NodeType name
/// Test whether a node has the supplied Rust grammar kind.
let private is kindName node = nodeType node = kind kindName

/// Read direct parameters from a Rust function or closure.
let private parameters node =
    nodeField "parameters" node
    |> Option.map (fun list ->
        let children = nodeNamedChildren list

        if is "closure_parameters" list then
            children
        else
            children |> List.filter (is "parameter"))
    |> Option.defaultValue []

/// Identify receiver syntax without counting it as a caller-supplied argument.
let private hasSelfParameter node =
    nodeField "parameters" node
    |> Option.exists (fun list -> nodeNamedChildren list |> List.exists (is "self_parameter"))

/// Keep an associated method out of the module-function count while retaining its body metrics.
let private callableViews node =
    match nodeType node with
    | NodeType "function_item" ->
        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = NamedDefinition
                BindingName = nodeField "name" node |> Option.map nodeText
                Parameters = parameters node
            }
        ]
    | NodeType "closure_expression" ->
        let role, name =
            match nodeParent node with
            | Some binding when is "let_declaration" binding ->
                let name = nodeField "pattern" binding |> Option.map nodeText

                let scope =
                    nodeParent binding
                    |> Option.map nodeType
                    |> function
                        | Some(NodeType "source_file") -> BoundAnonymous ModuleBinding
                        | _ -> InlineAnonymous

                scope, name
            | _ -> InlineAnonymous, None

        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = role
                BindingName = name
                Parameters = parameters node
            }
        ]
    | _ -> []

/// Extract the explicit type and simple binding name from a Rust parameter.
let private typedParameter node =
    match nodeField "pattern" node, nodeField "type" node with
    | Some name, Some declaredType when is "identifier" name ->
        Some
            {
                Name = nodeText name
                Type = nodeText declaredType
            }
    | _ -> None

/// Count the arms of a Rust match as its explicit alternatives.
///
/// invariant: valid Rust matches are exhaustive, so no implicit unmatched path is added.
let private branchCount node =
    if not (is "match_expression" node) then
        None
    else
        let arms =
            nodeField "body" node
            |> Option.map nodeNamedChildren
            |> Option.defaultValue []
            |> List.filter (is "match_arm")

        Some arms.Length

/// Keep match arm bodies nested under their dispatch for cognitive scoring.
let private cognitiveStructure node =
    if is "match_expression" node then
        Some(Flow(Structural, nodeField "body" node |> Option.toList))
    else
        CognitiveSyntax.classify
            [
                kind "if_expression"
                kind "for_expression"
                kind "while_expression"
                kind "loop_expression"
            ]
            node

/// Remove Rust decimal separators and type suffixes before numeric parsing.
let private numericLiteralText node =
    nodeText node
    |> fun text -> Regex.Replace(text, "_?(?:u(?:8|16|32|64|128|size)|i(?:8|16|32|64|128|size)|f(?:32|64))$", "")
    |> fun text -> text.Replace("_", "")

/// Unwrap a single-literal variant constructor such as `Some("x")` or `Ok(3)` to its literal; any other
/// operand is returned unchanged.
///
/// decision: a capitalized callee marks a tuple-struct or enum-variant constructor by Rust naming
/// convention; lowercase calls stay opaque because their argument is an input, not the compared value.
let private constructorLiteral node =
    let isLiteral argument =
        List.contains
            (nodeType argument)
            [
                kind "string_literal"
                kind "integer_literal"
                kind "float_literal"
                kind "char_literal"
                kind "boolean_literal"
            ]

    let isConstructor callee =
        let name =
            if is "scoped_identifier" callee then
                nodeField "name" callee
            elif is "identifier" callee then
                Some callee
            else
                None

        name
        |> Option.exists (fun identifier -> System.Char.IsUpper((nodeText identifier).[0]))

    match nodeField "function" node, nodeField "arguments" node |> Option.map nodeNamedChildren with
    | Some callee, Some [ argument ] when is "call_expression" node && isConstructor callee && isLiteral argument ->
        argument
    | _ -> node

/// Adapt the official tree-sitter-rust v0.24.2 grammar to the shared pipeline.
let rustLanguageAdapter: LanguageAdapter =
    {
        Id = "rust"
        GrammarPath = "grammars/tree-sitter-rust.wasm"
        NodeTypes =
            {
                Block = Some(kind "block")
                Parameters = kind "parameters"
                IfStatement = Some(kind "if_expression")
                ElseClause = Some(kind "else_clause")
                ForStatement = Some(kind "for_expression")
                WhileStatement = Some(kind "while_expression")
                ConditionalExpression = None
                Lambda = Some(kind "closure_expression")
                ImportStatement = Some(kind "use_declaration")
                ImportFromStatement = None
                AdditionalImportTypes = []
                ExpressionStatement = Some(kind "expression_statement")
                Assignment = Some(kind "let_declaration")
                Module = Some(kind "source_file")
                ExportStatement = None
                Comment = Some(kind "line_comment")
                IntegerLiteral = Some(kind "integer_literal")
                FloatLiteral = Some(kind "float_literal")
                StringLiteral = Some(kind "string_literal")
            }
        IsFunctionDefinition = is "function_item"
        GetFunctionHeads =
            fun node ->
                [
                    {
                        ParametersRoot = node
                        Body = nodeField "body" node |> Option.defaultValue node
                    }
                ]
        GetCallableViews = callableViews
        ParameterChildTypes = [ kind "parameter" ]
        DecisionNodeTypes =
            [
                kind "if_expression"
                kind "for_expression"
                kind "while_expression"
                kind "loop_expression"
                kind "match_expression"
            ]
        CyclomaticBranchCount = branchCount
        GetCognitiveStructure = cognitiveStructure
        NestingControlTypes =
            [
                kind "if_expression"
                kind "for_expression"
                kind "while_expression"
                kind "loop_expression"
                kind "match_expression"
            ]
        GetBooleanOperator =
            fun node ->
                if not (is "binary_expression" node) then
                    None
                else
                    match nodeField "operator" node |> Option.map nodeText with
                    | Some "&&" -> Some And
                    | Some "||" -> Some Or
                    | _ -> None
        IsTryElseClause = fun _ -> false
        VariableReferenceNodeTypes = [ kind "identifier"; kind "field_expression"; kind "scoped_identifier" ]
        ExtractTypedParameter = typedParameter
        ExtractReturnType = fun node -> nodeField "return_type" node |> Option.map nodeText
        GenericBrackets = { Open = "<"; Close = ">" }
        PrimitiveTypeNames =
            Set.ofList
                [
                    "bool"
                    "char"
                    "i8"
                    "i16"
                    "i32"
                    "i64"
                    "i128"
                    "isize"
                    "u8"
                    "u16"
                    "u32"
                    "u64"
                    "u128"
                    "usize"
                    "f32"
                    "f64"
                    "String"
                ]
        KeywordOnlyBoundaryTypes = []
        GetBranchCondition =
            fun node ->
                if List.contains (nodeType node) [ NodeType "if_expression" ] then
                    nodeField "condition" node
                else
                    None
        DistinctTypeAdvice = "a newtype struct or enum"
        BooleanLabelAdvice = "Rust has no named arguments, so bind it to a named local or constant"
        // Single-literal constructors such as `Some("x")` unwrap so the literal is the compared operand.
        GetEqualityComparisons =
            fun node ->
                let polarity =
                    nodeField "operator" node
                    |> Option.bind (fun op ->
                        comparisonPolarity
                            {
                                Equal = [ "==" ]
                                NotEqual = [ "!=" ]
                            }
                            (nodeText op))

                match is "binary_expression" node, nodeField "left" node, nodeField "right" node, polarity with
                | true, Some left, Some right, Some polarity ->
                    [
                        {
                            Left = constructorLiteral left
                            Right = constructorLiteral right
                            Polarity = polarity
                        }
                    ]
                | _ -> []
        GetMatchStringCases = fun _ -> None
        CasePatterns = RustPatterns.casePatterns
        KeyLookups =
            Some
                {
                    Call = kind "call_expression"
                    ArgumentList = kind "arguments"
                    ArgumentItem = None
                    MethodName =
                        fun call ->
                            nodeField "function" call
                            |> Option.filter (is "field_expression")
                            |> Option.bind (nodeField "field")
                            |> Option.map nodeText
                    MaxArguments = 1
                    DisqualifyingArguments = []
                }
        GetMembershipComparisons = fun _ -> []
        IsMatchCaseLiteral =
            fun node ->
                List.contains
                    (nodeType node)
                    [
                        kind "integer_literal"
                        kind "char_literal"
                        kind "boolean_literal"
                        kind "string_literal"
                    ]
        GetElseIfBranches = fun _ -> []
        SubscriptNodeTypes = [ kind "index_expression" ]
        IsFormattedOrInterpolatedString = fun _ -> false
        IsDefaultParameterValue = fun _ -> false
        IsStructuralNumber = fun node -> nodeParent node |> Option.exists (is "array_type")
        NumericLiteralText = numericLiteralText
        IsBooleanLiteral = is "boolean_literal"
        IsPositionalCallArgument =
            fun node ->
                nodeParent node
                |> Option.exists (fun parent ->
                    is "arguments" parent
                    && (nodeParent parent |> Option.exists (is "call_expression")))
        IsSoleCallArgument =
            fun node ->
                nodeParent node
                |> Option.exists (fun arguments -> List.length (nodeNamedChildren arguments) = 1)
        IsExplicitConstant =
            fun node -> List.contains (nodeType node) [ kind "const_item"; kind "static_item"; kind "enum_variant" ]
        ImportInfo = RustImports.importInfo
        IsReExport = RustImports.isReExport
        IsTypeOnlyImport = fun _ -> false
        IsStandardLibraryImport = StandardLibrary.isRust
        // decision: an inline `mod` is a grouping the author already made, so its free functions are
        // judged together and apart from the rest of the file. Test modules are left out before scoping.
        ModuleScopeTypes = [ kind "mod_item" ]
        // decision: an impl block owns its methods for coherence; Rust structs contain fields,
        // while methods live in impl blocks and must not inflate the free-function count.
        IsClassDefinition = is "impl_item"
        IsStaticMethod = hasSelfParameter >> not
        GetClassName = fun node -> nodeField "type" node |> Option.map nodeText
        GetBaseClassNames = fun _ -> []
        GetErrorHandlingRegion = fun _ -> None
        GetFunctionLogicalItems =
            fun node ->
                nodeField "body" node
                |> Option.map nodeNamedChildren
                |> Option.defaultValue (nodeNamedChildren node)
        GetGuardedValidation = RustValidation.extract
    }
