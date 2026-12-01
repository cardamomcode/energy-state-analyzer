// # TypeScript
//
// Declarations, methods, arrows, and function expressions share callable scoring while named-function-only
// detectors keep their narrower boundary. TSX reuses this policy with its JSX-aware grammar.
// TypeScriptReExports.fs distinguishes declarative barrels from locally implemented responsibilities. This
// adapter implements ../Core/LanguageAdapter.fs and is selected by Registry.fs; all nodes borrow the
// current parsed tree.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Languages.TypeScript

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

// The TypeScript LanguageAdapter.
//
// tree-sitter-typescript is structurally close to Python's grammar: real block/body nodes, a
// distinct else_clause, and and/or (&&/||) each get their own node type as the operator-token child
// of a binary_expression. Every hook operates on a raw `Node` (Fable dynamic `obj`) through the
// TreeSitter typed accessors — matching how the TS reads `.type`/`.text`/`.children`/`.parent`/`.id`
// on `any` nodes. The TS guards every read with optional chaining (`node?.x`); that is defensive
// against a null node, but our detectors only ever hand these hooks real nodes reached by traversing
// from the root (or via the null-safe nodeParent accessor), so we read members directly and treat
// `.children` as an always-present list (empty when there are none).

/// Minimum word count for an import binding spelled `original as local`.
let private minimumAliasedImportParts = 3

/// Name TS's type-annotation node type shared across hooks.
///
/// decision: shared by extractTypedParameter/extractReturnType below — both check for TS's
/// type-annotation grammar node (`: <type>`); a literal repeated across both would trip the
/// magic-string detector's own duplicate-string check.
let private typeAnnotationNodeType = NodeType "type_annotation"

/// Name TS's type-identifier node type shared across hooks.
///
/// decision: shared by getClassName/getBaseClassNames below — both check a node's type against TS's
/// grammar node-type name for a class's own name identifier (distinct from a plain `identifier`,
/// which lower-cased bindings use); a literal repeated across both would trip the magic-string
/// detector's own duplicate-string check.
let private typeIdentifierNodeType = NodeType "type_identifier"
/// Grammar identity for try_statement nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private tryStatementNodeType = NodeType "try_statement"
/// Grammar identity for statement_block nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private statementBlockNodeType = NodeType "statement_block"
/// Grammar identity for catch_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private catchClauseNodeType = NodeType "catch_clause"
/// Grammar identity for finally_clause nodes, used to recognize syntax without comparing arbitrary source
/// text.
let private finallyClauseNodeType = NodeType "finally_clause"

/// Name TypeScript's function-declaration node type.
let private functionDeclarationNodeType = NodeType "function_declaration"

/// Name TypeScript's method node type.
let private methodDefinitionNodeType = NodeType "method_definition"

/// Name TypeScript's arrow-function node type.
let private arrowFunctionNodeType = NodeType "arrow_function"

/// Name TypeScript's function-expression node type.
let private functionExpressionNodeType = NodeType "function_expression"

/// Name TypeScript's parenthesized parameter container.
let private formalParametersNodeType = NodeType "formal_parameters"

/// Keep the existing TypeScript parameter-node contract in one reusable list.
let private parameterChildTypes =
    [ NodeType "required_parameter"; NodeType "optional_parameter" ]

/// Extract parenthesized or bare-arrow TypeScript parameters.
let private parametersOf (node: Node) =
    match nodeField "parameters" node, nodeField "parameter" node with
    | Some parameters, _ ->
        nodeChildren parameters
        |> List.filter (fun child -> parameterChildTypes |> List.contains (nodeType child))
    | None, Some parameter -> [ parameter ]
    | None, None -> []

/// Unwrap an optional export around a module-level declaration.
let private moduleDeclarationContainer (declaration: Node) =
    match nodeParent declaration with
    | Some parent when nodeType parent = NodeType "export_statement" -> nodeParent parent
    | parent -> parent

/// Classify a directly bound TypeScript function expression or arrow.
let private anonymousBinding (node: Node) : CallableRole * string option =
    match nodeParent node with
    | Some field when
        nodeType field = NodeType "public_field_definition"
        && (nodeField "value" field
            |> Option.exists (fun value -> nodeId value = nodeId node))
        ->
        BoundAnonymous ClassMemberBinding, (nodeField "name" field |> Option.map nodeText)
    | Some declarator when
        nodeType declarator = NodeType "variable_declarator"
        && (nodeField "value" declarator
            |> Option.exists (fun value -> nodeId value = nodeId node))
        ->
        let bindingName = nodeField "name" declarator |> Option.map nodeText

        let role =
            declarator
            |> nodeParent
            |> Option.bind moduleDeclarationContainer
            |> Option.filter (fun parent -> nodeType parent = NodeType "program")
            |> Option.map (fun _ -> BoundAnonymous ModuleBinding)
            |> Option.defaultValue InlineAnonymous

        role, bindingName
    | _ -> InlineAnonymous, None

/// Normalize TypeScript declarations, methods, arrows, and function expressions.
let private callableViews (node: Node) : CallableView list =
    match nodeType node with
    | nodeType when nodeType = functionDeclarationNodeType || nodeType = methodDefinitionNodeType ->
        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = NamedDefinition
                BindingName = nodeField "name" node |> Option.map nodeText
                Parameters = parametersOf node
            }
        ]
    | nodeType when nodeType = arrowFunctionNodeType || nodeType = functionExpressionNodeType ->
        let role, bindingName = anonymousBinding node

        [
            {
                Anchor = node
                Body = nodeField "body" node |> Option.defaultValue node
                ReturnTypeRoot = node
                Role = role
                BindingName = bindingName
                Parameters = parametersOf node
            }
        ]
    | _ -> []

/// Read the named statements inside the recognized body block, falling back to direct named children when
/// no block is present.
let private bodyItems (node: Node) : Node list =
    let children = nodeNamedChildren node

    match children |> List.tryFind (fun child -> nodeType child = statementBlockNodeType) with
    | Some block -> nodeNamedChildren block
    | None -> children

/// Preserve protected work, combined recovery work, and individual handler or cleanup bodies.
let private errorHandlingRegion (node: Node) : ErrorHandlingRegion option =
    if nodeType node <> tryStatementNodeType then
        None
    else
        let children = nodeNamedChildren node

        children
        |> List.tryFind (fun child -> nodeType child = statementBlockNodeType)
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

/// Extract the extends_clause target names from a class heritage subtree.
///
/// decision: split out of getBaseClassNames into their own functions, each checking a single node
/// type, rather than several `c.type === '...'` comparisons against the same `heritage` subtree in
/// one function — that shape is exactly what the primitive-obsession detector's stringly-typed
/// control-flow check flags as a switch-like branch on an ad hoc string tag.
let private extendsTargetNames (heritage: Node) : string list =
    let extendsClause =
        nodeChildren heritage
        |> List.tryFind (fun c -> nodeType c = NodeType "extends_clause")

    let extendsTarget =
        match extendsClause with
        | Some ec -> nodeChildren ec |> List.tryFind (fun c -> nodeType c <> NodeType "extends")
        | None -> None

    match extendsTarget with
    | Some t -> [ nodeText t ]
    | None -> []

/// Read direct type identifiers from an implements clause for class-relatedness signals; absent or
/// unrecognized targets contribute no names.
let private implementsTargetNames (heritage: Node) : string list =
    let implementsClause =
        nodeChildren heritage
        |> List.tryFind (fun c -> nodeType c = NodeType "implements_clause")

    match implementsClause with
    | Some ic ->
        nodeChildren ic
        |> List.filter (fun c -> nodeType c = typeIdentifierNodeType)
        |> List.map nodeText
    | None -> []

/// Recognize `import type { ... } from "..."`, which compilation erases entirely.
///
/// decision: only the statement-level `type` keyword counts. An import whose specifiers are each marked
/// `type` still loads the module under `verbatimModuleSyntax`, so it remains a runtime dependency.
/// `import type X = require("…")` carries the same keyword and is recognized. Flow's `import typeof` is not,
/// so it always counts; missing a type-only import errs toward counting it.
let private isTypeOnlyImport (node: Node) : bool =
    nodeType node = NodeType "import_statement"
    && nodeChildren node
       |> List.exists (fun child -> not (nodeIsNamed child) && nodeType child = NodeType "type")

/// Expose TypeScript arrows as closure syntax while preserving named-definition scope for unrelated detectors.
///
/// decision: classifies arrows and function expressions through GetCallableViews for complexity and
/// parameter analysis while IsFunctionDefinition remains limited to declarations and methods, so
/// named-function-only detectors do not broaden implicitly.
let typeScriptLanguageAdapter: LanguageAdapter =
    {
        Id = "typescript"
        GrammarPath = "grammars/tree-sitter-typescript.wasm"
        NodeTypes =
            {
                Block = Some(NodeType "statement_block")
                Parameters = formalParametersNodeType
                IfStatement = Some(NodeType "if_statement")
                ElseClause = Some(NodeType "else_clause")
                ForStatement = Some(NodeType "for_statement")
                WhileStatement = Some(NodeType "while_statement")
                ConditionalExpression = Some(NodeType "ternary_expression")
                Lambda = Some arrowFunctionNodeType
                ImportStatement = Some(NodeType "import_statement")
                // import_statement already covers every import form.
                ImportFromStatement = None
                AdditionalImportTypes = []
                ExpressionStatement = Some(NodeType "expression_statement")
                Assignment = Some(NodeType "lexical_declaration")
                Module = Some(NodeType "program")
                ExportStatement = Some(NodeType "export_statement")
                Comment = Some(NodeType "comment")
                // TS doesn't distinguish int/float, both are "number".
                IntegerLiteral = Some(NodeType "number")
                FloatLiteral = None
                StringLiteral = Some(NodeType "string")
            }
        IsFunctionDefinition =
            fun node ->
                nodeType node = functionDeclarationNodeType
                || nodeType node = methodDefinitionNodeType
        // TypeScript has no merged-binding shape: one definition node is one function.
        GetFunctionHeads = fun node -> [ { ParametersRoot = node; Body = node } ]
        GetCallableViews = callableViews
        IsStaticMethod =
            fun node ->
                let declaration =
                    match nodeParent node with
                    | Some parent when nodeType parent = NodeType "public_field_definition" -> parent
                    | _ -> node

                nodeChildren declaration |> List.exists (fun child -> nodeText child = "static")
        ParameterChildTypes = parameterChildTypes
        DecisionNodeTypes =
            [
                NodeType "if_statement"
                NodeType "for_statement"
                NodeType "for_in_statement"
                NodeType "while_statement"
                NodeType "catch_clause"
                NodeType "ternary_expression"
                NodeType "switch_statement"
            ]
        CyclomaticBranchCount =
            fun node ->
                if nodeType node <> NodeType "switch_statement" then
                    None
                else
                    let cases =
                        nodeNamedChildren node
                        |> List.collect nodeNamedChildren
                        |> List.filter (fun child ->
                            nodeType child = NodeType "switch_case"
                            || nodeType child = NodeType "switch_default")

                    let hasFallback =
                        cases
                        |> List.exists (fun caseClause -> nodeType caseClause = NodeType "switch_default")

                    Some(cases.Length + if hasFallback then 0 else 1)
        GetCognitiveStructure =
            CognitiveSyntax.classify
                [
                    NodeType "if_statement"
                    NodeType "for_statement"
                    NodeType "for_in_statement"
                    NodeType "while_statement"
                    NodeType "catch_clause"
                    NodeType "switch_statement"
                    NodeType "do_statement"
                ]
        NestingControlTypes =
            [
                NodeType "if_statement"
                NodeType "for_statement"
                NodeType "for_in_statement"
                NodeType "while_statement"
                NodeType "try_statement"
            ]
        GetBooleanOperator =
            fun node ->
                if nodeType node <> NodeType "binary_expression" then
                    None
                else
                    nodeChildren node
                    |> List.tryFind (fun c -> nodeType c = NodeType "&&" || nodeType c = NodeType "||")
                    |> Option.map (fun c -> if nodeType c = NodeType "&&" then And else Or)
        // JS/TS try/catch has no else-branch construct.
        IsTryElseClause = fun _ -> false
        VariableReferenceNodeTypes = [ NodeType "identifier"; NodeType "member_expression" ]
        ExtractTypedParameter =
            fun node ->
                if
                    nodeType node <> NodeType "required_parameter"
                    && nodeType node <> NodeType "optional_parameter"
                then
                    None
                else
                    let nameNode =
                        nodeChildren node |> List.tryFind (fun c -> nodeType c = NodeType "identifier")

                    let typeAnnotation =
                        nodeChildren node |> List.tryFind (fun c -> nodeType c = typeAnnotationNodeType)

                    nameNode
                    |> Option.bind (fun n ->
                        typeAnnotation
                        |> Option.bind (fun ta ->
                            // type_annotation's children are [':', <the actual type node>].
                            nodeChildren ta
                            |> List.tryFind (fun c -> nodeType c <> NodeType ":")
                            |> Option.map (fun tn ->
                                {
                                    Name = nodeText n
                                    Type = nodeText tn
                                })))
        ExtractReturnType =
            fun node ->
                // decision: scans only the function node's own direct children — a parameter's
                // type_annotation lives two levels deeper (inside formal_parameters), so this can't
                // accidentally pick up a parameter's type instead of the return type.
                nodeChildren node
                |> List.tryFind (fun c -> nodeType c = typeAnnotationNodeType)
                |> Option.bind (fun ta ->
                    nodeChildren ta
                    |> List.tryFind (fun c -> nodeType c <> NodeType ":")
                    |> Option.map nodeText)
        GenericBrackets = { Open = "<"; Close = ">" }
        PrimitiveTypeNames = Set.ofList [ "string"; "number"; "boolean" ]
        // TS has no enforced-keyword-only parameter syntax — see the field doc in Core/LanguageAdapter.fs.
        KeywordOnlyBoundaryTypes = []
        GetBranchCondition =
            fun node ->
                if List.contains (nodeType node) [ NodeType "if_statement"; NodeType "ternary_expression" ] then
                    nodeField "condition" node
                else
                    None
        DistinctTypeAdvice = "a branded type (a nominal/opaque type with zero runtime overhead)"
        BooleanLabelAdvice = "Name it at the call site with an object-literal field"
        GetEqualityComparisons =
            binaryComparisons
                {
                    Equal = [ "==="; "==" ]
                    NotEqual = [ "!=="; "!=" ]
                }
                (NodeType "binary_expression")
        // TS's switch-on-string is a documented gap shared with Python/Kotlin/C++ — only F#'s `match` gets
        // the dedicated string-case hook.
        GetMatchStringCases = fun _ -> None
        CasePatterns =
            {
                Wrappers = []
                IsPatternSlot = fieldPatternSlot (NodeType "switch_case") "value"
            }
        KeyLookups =
            Some
                {
                    Call = NodeType "call_expression"
                    ArgumentList = NodeType "arguments"
                    ArgumentItem = None
                    MethodName =
                        fun call ->
                            nodeField "function" call
                            |> Option.filter (fun callee -> nodeType callee = NodeType "member_expression")
                            |> Option.bind (nodeField "property")
                            |> Option.map nodeText
                    MaxArguments = 1
                    DisqualifyingArguments = []
                }
        // TS's set-membership idiom is `[...].includes(x)`, a call_expression rather than a comparison
        // node — not modeled here; repeated equality checks still accumulate via getEqualityComparisons.
        GetMembershipComparisons = fun _ -> []
        IsMatchCaseLiteral = fun node -> nodeType node = NodeType "string" || nodeType node = NodeType "number"
        // `else if` has no flat elif node in this grammar — it's a nested if_statement one level inside
        // else_clause, which the match-opportunity detector walks itself.
        GetElseIfBranches = fun _ -> []
        SubscriptNodeTypes = [ NodeType "subscript_expression" ]
        // TS has no node type where an interpolated/formatted string still shares stringLiteral's node
        // type — template literals parse as `template_string`, which the traversal never visits as a
        // string literal in the first place.
        IsFormattedOrInterpolatedString = fun _ -> false
        IsDefaultParameterValue =
            fun node ->
                // decision: compares node identity by `.id`, not reference equality — see the matching
                // comment in Python.fs's IsFormattedOrInterpolatedString for why (web-tree-sitter mints a
                // fresh JS wrapper on every accessor, so `.id` is the stable identity).
                // decision: a parameter with a default value (`x: number = 1`) still parses as
                // `required_parameter`, not `optional_parameter` (that node type is reserved for `x?:
                // number`) — so this checks for the `=` child rather than trusting the parameter's own
                // node type to signal "has a default".
                match nodeParent node with
                | Some parent when
                    nodeType parent = NodeType "required_parameter"
                    || nodeType parent = NodeType "optional_parameter"
                    ->
                    let pc = nodeChildren parent

                    List.exists (fun c -> nodeType c = NodeType "=") pc
                    && (match List.tryItem (List.length pc - 1) pc with
                        | Some last -> nodeId last = nodeId node
                        | None -> false)
                | _ -> false
        IsStructuralNumber = fun _ -> false
        NumericLiteralText = nodeText
        IsBooleanLiteral = fun node -> nodeType node = NodeType "true" || nodeType node = NodeType "false"
        // An object-literal field (`{ retries: true }`) wraps the literal in `pair` inside `object`, so
        // a labeled boolean's parent is never `arguments` directly.
        IsPositionalCallArgument =
            fun node ->
                match nodeParent node with
                | Some parent ->
                    match nodeParent parent with
                    | Some gp ->
                        nodeType parent = NodeType "arguments"
                        && nodeType gp = NodeType "call_expression"
                    | None -> false
                | None -> false
        IsSoleCallArgument =
            fun node ->
                nodeParent node
                |> Option.exists (fun arguments -> List.length (nodeNamedChildren arguments) = 1)
        // TS's `const` is block-scoping, not a compile-time-constant marker (unlike Kotlin's `const val`)
        // — module-scope lexical_declaration is the only signal here.
        IsExplicitConstant = fun _ -> false
        // Named imports bind local names; namespace imports retain a single qualified module binding.
        ImportInfo =
            fun node ->
                let source =
                    match nodeChildren node |> List.tryFind (fun c -> nodeType c = NodeType "string") with
                    | Some s -> nodeText s
                    | None -> nodeText node

                let text = nodeText node
                let openBrace = text.IndexOf('{')
                let closeBrace = text.IndexOf('}')

                if openBrace >= 0 && closeBrace > openBrace then
                    let bindings =
                        text.Substring(openBrace + 1, closeBrace - openBrace - 1).Split(',')
                        |> Array.toList
                        |> List.map (fun name -> name.Trim().Replace("type ", ""))
                        |> List.filter (fun name -> name <> "")
                        |> List.map (fun name ->
                            let parts = name.Split([| ' ' |], System.StringSplitOptions.RemoveEmptyEntries)
                            let imported = parts.[0]

                            let local =
                                if parts.Length >= minimumAliasedImportParts && parts.[1] = "as" then
                                    parts.[2]
                                else
                                    imported

                            {
                                ImportedName = imported
                                LocalName = local
                            })

                    [
                        {
                            Kind = Members
                            Source = source
                            Bindings = bindings
                        }
                    ]
                elif text.Contains("* as ") then
                    [
                        {
                            Kind = Module
                            Source = source
                            Bindings = []
                        }
                    ]
                else
                    [
                        {
                            Kind = Module
                            Source = source
                            Bindings = []
                        }
                    ]
        IsReExport = TypeScriptReExports.isReExport
        IsTypeOnlyImport = isTypeOnlyImport
        IsStandardLibraryImport = StandardLibrary.isTypeScript
        ModuleScopeTypes = []
        // `abstract class Foo` parses as its own node type, distinct from a plain `class Foo`.
        IsClassDefinition =
            fun node ->
                nodeType node = NodeType "class_declaration"
                || nodeType node = NodeType "abstract_class_declaration"
        GetClassName =
            fun node ->
                nodeChildren node
                |> List.tryFind (fun c -> nodeType c = typeIdentifierNodeType)
                |> Option.map nodeText
        // `class Foo extends Bar implements Baz, Qux {}` -> ['Bar', 'Baz', 'Qux']. extends_clause wraps
        // a single expression (usually an identifier, occasionally `Foo.Bar` as a member_expression);
        // implements_clause lists one or more type_identifier siblings directly.
        GetBaseClassNames =
            fun node ->
                match
                    nodeChildren node
                    |> List.tryFind (fun c -> nodeType c = NodeType "class_heritage")
                with
                | Some heritage -> extendsTargetNames heritage @ implementsTargetNames heritage
                | None -> []
        GetErrorHandlingRegion = errorHandlingRegion
        GetFunctionLogicalItems = bodyItems
        GetGuardedValidation =
            ValidationSyntax.extract
                {
                    Containers = [ NodeType "statement_block" ]
                    Conditional = NodeType "if_statement"
                    Rejections = [ NodeType "throw_statement" ]
                    Return = Some(NodeType "return_statement")
                    FailureCalls = []
                    EmptyValues = [ "undefined" ]
                    IsNonExecutable = fun _ -> false
                    BooleanLiteralValue =
                        fun node ->
                            if nodeType node = NodeType "true" then Some LiteralTrue
                            elif nodeType node = NodeType "false" then Some LiteralFalse
                            else None
                    // decision: `asserts` signatures and `x is T` type predicates carry the narrowing
                    // across the call site, so a boolean validator spelled against them is not a plain
                    // boolean leak; constructors were already excluded for the same reason.
                    PreservesCheckedInformation =
                        fun node _ ->
                            nodeNamedChildren node
                            |> List.exists (fun child ->
                                nodeType child = NodeType "asserts_annotation"
                                || nodeType child = NodeType "type_predicate_annotation"
                                || (nodeType child = NodeType "property_identifier"
                                    && nodeText child = "constructor"))
                }
    }

/// Analyze TSX with the TypeScript detectors and a JSX-aware grammar.
///
/// decision: keep a separate parser identity so CLI and editor grammar caches cannot reuse the
/// plain TypeScript parser for JSX, while .ts retains support for angle-bracket type assertions.
let tsxLanguageAdapter: LanguageAdapter =
    { typeScriptLanguageAdapter with
        Id = "typescriptreact"
        GrammarPath = "grammars/tree-sitter-tsx.wasm"
    }
