// # LanguageAdapter
//
// The adapter contract translates grammar-specific trees into facts the shared detectors can consume:
// callable bodies and roles, parameter/type text, branching, recovery regions, imports, and literal
// exemptions. Missing or unsupported syntax produces optional or empty evidence rather than inferred
// semantic knowledge. Nodes in these views borrow the parsed tree; only findings may outlive it.
// Implementations live in ../Languages/Registry.fs and its registered modules.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Core.LanguageAdapter

open Energy.Core.TreeSitter

// Per-grammar knowledge for the detectors.
//
// decision: LanguageAdapter is a class-less interface of predicate callbacks;
// the idiomatic F# shape is a record of functions — data + behavior, no interface ceremony. Each
// hook becomes one record field with a pure signature.
//
// invariant: a `null`-returning hook becomes an `option`, and a null nodeTypes field becomes
// `NodeType option`. A None/null field never matches any real node.type, so the corresponding check
// degrades to "never fires" instead of needing a guard at every detector call site.
//
// decision: nodes stay Fable dynamic (`obj`) with this typed accessor layer — mirrors the current
// TS reading `.type`/`.text`/`.children` on `any` nodes — so detectors and language modules see
// pure F# signatures (Node -> bool, etc.) with no `any` leaking into our code.

/// A boolean operator node: `and` or `or`. Grammars differ on whether these get their own node
/// type (Python) or are just a binary/infix expression whose operator token is &&/|| (TS, F#).
type BooleanOperator =
    | And
    | Or

/// The contribution before visiting a control-flow body: Structural adds one plus current nesting;
/// Hybrid and Fundamental add one. The surrounding Flow separately identifies nested children.
type CognitiveIncrement =
    | Structural
    | Hybrid
    | Fundamental

/// Grammar-normalized cognitive structure. Flow lists children entering deeper nesting; Closure
/// increases nesting for its children without its own increment, and BooleanGroup unwraps a sequence.
type CognitiveStructure =
    | Flow of CognitiveIncrement * Node list
    | Closure
    | BooleanGroup of Node

/// A parameter's declared name + type text, when it carries an explicit annotation.
type TypedParameter = { Name: string; Type: string }

/// The bracket characters wrapping generic type arguments (`[` `]` for Python, `<` `>` for TS/Kotlin/F#).
type GenericBrackets = { Open: string; Close: string }

/// One handler or cleanup clause, with body syntax separated from its header.
type RecoveryBody = { Anchor: Node; Items: Node list }

/// One try boundary with a diagnostic Anchor, syntax spans in ProtectedBody for line counts,
/// direct ProtectedItems and combined RecoveryItems for work-share counts, and separately anchored
/// RecoveryBodies for per-handler/cleanup line limits. All nodes borrow the live tree.
type ErrorHandlingRegion =
    {
        Anchor: Node
        ProtectedBody: Node list
        ProtectedItems: Node list
        RecoveryItems: Node list
        RecoveryBodies: RecoveryBody list
    }

/// Whether a comparison tests for equality (`==`, `===`, F#'s `=`) or inequality (`!=`, `!==`, `<>`, `/=`).
type ComparisonPolarity =
    | Equal
    | NotEqual

/// One direct equality or inequality comparison a node represents. A list rather than a single pair
/// because Python's chained `a == b != c` parses as one comparison_operator holding two comparisons.
/// Operand literals are already unwrapped to the real literal node by the caller.
///
/// decision: inequality shares this record, tagged by Polarity, so each adapter reads comparison
/// operators in one place; dispatch-oriented consumers (match opportunities, stringly-typed control
/// flow) keep only Equal, while magic strings treat both as decision points.
type EqualityComparison =
    {
        Left: Node
        Right: Node
        Polarity: ComparisonPolarity
    }

/// A grammar's spellings for its equality and inequality operator tokens.
type ComparisonOperators =
    {
        Equal: string list
        NotEqual: string list
    }

/// Classify an operator token's text, or None when it is neither an equality nor an inequality operator.
let comparisonPolarity (operators: ComparisonOperators) (operatorText: string) =
    if List.contains operatorText operators.Equal then
        Some Equal
    elif List.contains operatorText operators.NotEqual then
        Some NotEqual
    else
        None

/// Normalize a binary node of the given type whose children are an operand, an anonymous comparison
/// operator token, and an operand; other node types, operators, and child shapes yield no comparison.
let binaryComparisons (operators: ComparisonOperators) (binaryType: NodeType) (node: Node) =
    let operator =
        if nodeType node = binaryType then
            nodeChildren node
            |> List.tryPick (fun child ->
                if nodeIsNamed child then
                    None
                else
                    comparisonPolarity operators (nodeText child)
                    |> Option.map (fun polarity -> child, polarity))
        else
            None

    match operator with
    | Some(token, polarity) ->
        // decision: compare operand identity by node id, not structural equality.
        match nodeChildren node |> List.filter (fun child -> nodeId child <> nodeId token) with
        | [ left; right ] ->
            [
                {
                    Left = left
                    Right = right
                    Polarity = polarity
                }
            ]
        | _ -> []
    | None -> []

/// One 'variable in (literal, literal, ...)' membership check ({ left; values }) — Python's `in`
/// over a tuple/list/set literal of strings. Empty for languages with no direct equivalent (TS's
/// `.includes()` is a call expression; F# has none).
type MembershipComparison = { Left: Node; Values: string list }

/// Where a grammar places literals inside match/switch case patterns. A literal is a case pattern when
/// its ancestors, climbing only through Wrappers, reach a node whose IsPatternSlot accepts the last
/// climbed child as that arm's pattern.
///
/// invariant: IsPatternSlot rejects guards and arm bodies, so a result string such as
/// `"a" => "result"` never counts as a case pattern.
type CasePatternSyntax =
    {
        // Pattern node types a literal may sit inside: or-patterns, tuple and constructor patterns, and
        // literal wrappers such as F#'s `const` or C#'s `constant_pattern`.
        Wrappers: NodeType list
        // Whether the child (second argument) occupies the pattern position of the parent (first
        // argument), such as a match arm, switch case, or case clause.
        IsPatternSlot: Node -> Node -> bool
    }

/// Case-pattern syntax for grammars without a string-dispatching match or switch.
let noCasePatterns =
    {
        Wrappers = []
        IsPatternSlot = fun _ _ -> false
    }

/// Accept a child of the given parent type that occupies the named, possibly repeated, grammar field.
let fieldPatternSlot (parentType: NodeType) (field: string) (parent: Node) (child: Node) =
    nodeType parent = parentType
    && (nodeFieldChildren field parent
        |> List.exists (fun slot -> nodeId slot = nodeId child))

/// Where a grammar places the key argument of a receiver method call such as `map.get("key")`. A literal
/// is that argument when it, or its ArgumentItem wrapper, is the first named child of an ArgumentList
/// whose parent is a Call that MethodName reads as a receiver method.
type KeyLookupSyntax =
    {
        // Call expression node type that owns the argument list.
        Call: NodeType
        // Argument list node type directly under the call.
        ArgumentList: NodeType
        // Per-argument wrapper between the list and the literal (Kotlin's value_argument), if any.
        ArgumentItem: NodeType option
        // Read a call's receiver method name; None for free-function calls such as `get("x")`.
        MethodName: Node -> string option
        // Largest accepted argument count: 1 for a map lookup, 2 where a default may follow the key.
        MaxArguments: int
        // Argument node types that rule the call out wherever they appear. Python's `dict.get` takes no
        // keyword or unpacked arguments, so `session.get("users", timeout=5)` is some other `get`.
        DisqualifyingArguments: NodeType list
    }

/// The polarity of a boolean literal node, when an adapter can read one.
///
/// decision: a DU rather than `bool option` so the polarity is self-documenting at call sites
/// (`Some LiteralFalse`) and never appears as a bare positional boolean argument.
type BooleanLiteralPolarity =
    | LiteralTrue
    | LiteralFalse

/// Information exposed after a rejecting guard succeeds.
type ValidationSuccess =
    | UnchangedInput of Node
    | NoValue
    /// A literal success verdict that discards the checked value.
    ///
    /// decision: a boolean literal is its own case, not UnchangedInput, because it can never be
    /// the checked parameter — a literal success value replaces the value with its verdict, the
    /// third leak shape beside identity returns and absent success values.
    | BareBoolean of Node

/// State when an identity return has enough syntax evidence without a parameter annotation.
type IdentityReturnPolicy =
    | RequireParameterAnnotation
    | AcceptUntypedParameter

/// A syntactically established rejecting guard and its success result.
type GuardedValidation =
    {
        Anchor: Node
        Condition: Node
        Success: ValidationSuccess
        IdentityReturnPolicy: IdentityReturnPolicy
    }

/// One logical function inside a definition node. Most grammars have exactly one (the definition
/// node itself). F#'s `and`-binding (a mutually recursive `let rec f ... and g ...`) parses as a
/// single `function_or_value_defn` holding several `function_declaration_left` heads, each with its
/// own parameters and body — `GetFunctionHeads` splits it into one view per head.
type FunctionHead =
    {
        // The node whose children carry this head's parameter patterns; `findParametersNode` runs
        // against it. For a single-head definition this is the definition node itself.
        ParametersRoot: Node
        // The node whose subtree is this head's body — drives per-function stringly-typed control
        // flow and anchors that head's violation position. For a single-head definition this is the
        // definition node itself.
        Body: Node
    }

/// The syntax boundary that directly owns an anonymous callable binding.
type AnonymousBindingScope =
    | ModuleBinding
    | ClassMemberBinding

/// The role a callable plays independently of the grammar node used to spell it.
type CallableRole =
    | NamedDefinition
    | BoundAnonymous of AnonymousBindingScope
    | InlineAnonymous

/// A grammar-neutral callable prepared for complexity, parameter, and coherence analysis.
///
/// decision: callable role is explicit and separate from syntax node type because equivalent
/// lambda/function-expression forms can be a file responsibility, a class member, or an inline
/// callback depending on their direct binding context.
/// invariant: adding anonymous callables does not broaden named-function-only detectors; consumers
/// opt into GetCallableViews while IsFunctionDefinition/GetFunctionHeads retain their prior scope.
type CallableView =
    {
        Anchor: Node
        Body: Node
        ReturnTypeRoot: Node
        Role: CallableRole
        BindingName: string option
        Parameters: Node list
    }

/// Import visibility forms: a module binding, selected members, wildcard names, an opened lexical scope, or
/// a textual header. Import coherence distinguishes their different scope costs.
type ImportKind =
    | Module
    | Members
    | Wildcard
    | ScopeOpen
    | Header

/// One imported name and the local spelling introduced by an alias or direct binding.
type ImportBinding =
    {
        ImportedName: string
        LocalName: string
    }

/// Normalized import source, visibility kind, and explicit bindings; this records syntax rather than
/// resolving the imported module.
type ImportInfo =
    {
        Kind: ImportKind
        Source: string
        Bindings: ImportBinding list
    }

/// Node-type fields per grammar, using options where a grammar has no equivalent node.
///
/// decision: uses `NodeType option` fields instead of required fields for grammar gaps (e.g. F#'s
/// missing block node, TypeScript's ternary not reused for if/else) — one field per current
/// LanguageNodeTypes member.
type NodeTypes =
    {
        Block: NodeType option
        Parameters: NodeType
        IfStatement: NodeType option
        ElseClause: NodeType option
        ForStatement: NodeType option
        WhileStatement: NodeType option
        ConditionalExpression: NodeType option
        Lambda: NodeType option
        ImportStatement: NodeType option
        ImportFromStatement: NodeType option
        AdditionalImportTypes: NodeType list
        ExpressionStatement: NodeType option
        Assignment: NodeType option
        Module: NodeType option
        // Wraps a top-level assignment when explicitly exported (e.g. TS `export const x = ...`),
        // between the assignment and the module root. Null for grammars with no such wrapper
        // (Python, F#).
        ExportStatement: NodeType option
        Comment: NodeType option
        IntegerLiteral: NodeType option
        FloatLiteral: NodeType option
        StringLiteral: NodeType option
    }

/// Per-grammar knowledge as a record of pure predicate hooks over tree-sitter nodes.
///
/// decision: a function that decides something about a node takes the raw `Node` and returns a pure
/// F# value; null-returning hooks become `... option`. The record below is the full current surface.
type LanguageAdapter =
    {
        Id: string
        // Relative to the extension/project root, e.g. 'grammars/tree-sitter-python.wasm'.
        GrammarPath: string
        NodeTypes: NodeTypes
        // Whether this node is a named function for detectors using GetFunctionHeads. Callable-wide
        // complexity, parameter, and coherence consumers use GetCallableViews independently.
        //
        // decision: a predicate instead of a plain node-type set — some grammars can't tell "function"
        // apart from other things by type alone (e.g. F#'s function_or_value_defn also covers plain
        // `let x = 5` and monadic `let!` bindings, distinguished only by their children).
        IsFunctionDefinition: Node -> bool
        // Given a node for which IsFunctionDefinition is true, decompose it into the logical functions
        // it contains. Most grammars return a single view wrapping the node itself (one function per
        // definition node). F# splits an `and`-binding into one view per `function_declaration_left`
        // head, so each head's parameters and body are analyzed independently rather than merged into
        // the first head's.
        //
        // decision: a hook rather than a detector-side special case — the merged-binding shape is a
        // grammar fact only the adapter knows, and every consumer (parameter-count, primitive-obsession
        // swap-risk + stringly control flow, type-cohesion) shares the same per-head views.
        GetFunctionHeads: Node -> FunctionHead list
        // Return the independently analyzable callable views represented by this syntax node. Most
        // nodes return none; F# mutually recursive definitions return one view per logical head.
        GetCallableViews: Node -> CallableView list
        // Node types that count as "one parameter" among a parameters node's children.
        ParameterChildTypes: NodeType list
        // Node types that count as a decision point for cyclomatic complexity, EXCLUDING boolean and/or
        // (matched via GetBooleanOperator, since several grammars reuse one generic binary-expression
        // node type for every infix operator instead of giving and/or their own node type).
        DecisionNodeTypes: NodeType list
        // Number of mutually exclusive control-flow outcomes for a multi-way decision node, including
        // an implicit unmatched path where it has no fallback arm. Returns None for ordinary binary
        // decisions, which therefore have two outcomes. This makes match/switch/when use their real
        // branch count for McCabe complexity instead of contributing one unconditionally.
        CyclomaticBranchCount: Node -> int option
        // Grammar-specific branches and bodies, independent of optional block wrappers.
        GetCognitiveStructure: Node -> CognitiveStructure option
        // Control-flow node types that count toward nesting-depth violations.
        NestingControlTypes: NodeType list
        // Recognize logical AND/OR only; arithmetic and unsupported operators return None.
        GetBooleanOperator: Node -> BooleanOperator option
        // Whether this node is specifically a try-statement's `else` clause, as opposed to if/for/while's
        // `else` (several grammars reuse one else-clause node type for all of them). Only a try's else is
        // a cyclomatic decision point; always false for grammars with no try-else construct.
        IsTryElseClause: Node -> bool
        // Node types that count as "a reference to a plain variable" for the primitive-obsession
        // detector's stringly-typed-control-flow check (Python: identifier/attribute, TS:
        // identifier/member_expression, F#: long_identifier_or_op — whose .text is already the bare name).
        VariableReferenceNodeTypes: NodeType list
        // Given a candidate parameter node (one of ParameterChildTypes), returns its name and declared
        // type text if it carries an explicit annotation, else None (untyped/inferred -> None). Drives
        // the primitive-obsession detector's parameter-swap-risk check.
        ExtractTypedParameter: Node -> TypedParameter option
        // Given any node, returns the tested expression when the node is a two-way branch (an `if`
        // statement or expression, an `elif`, or a conditional/ternary expression), else None. Drives the
        // primitive-obsession detector's flag-argument check; loops and multi-way dispatch are not branches
        // here.
        GetBranchCondition: Node -> Node option
        // Given a function-definition node, returns its declared return-type text if annotated, else None
        // (inferred/untyped — same null-and-skip convention as ExtractTypedParameter). Drives the
        // file-coherence detector's type-cohesion signal alongside ExtractTypedParameter.
        ExtractReturnType: Node -> string option
        // Delimiters used by textual base-type normalization, without resolving type aliases.
        GenericBrackets: GenericBrackets
        // Unqualified primitive type names this language's swap-risk check treats as
        // interchangeable-and-therefore-risky (Python str/int/float/bool/bytes, TS string/number/
        // boolean, F# string/int/float/bool).
        PrimitiveTypeNames: Set<string>
        // Extracts a try boundary's protected and recovery/cleanup logical items. None means this node is
        // not a try boundary. Each grammar owns its body wrappers and handler shapes here.
        GetErrorHandlingRegion: Node -> ErrorHandlingRegion option
        // Returns the statement-like work items in a function. Implementations unwrap only structural body
        // containers; expressions and control structures stay one item, and nested functions stay separate.
        GetFunctionLogicalItems: Node -> Node list
        // Node types that mark "every parameter after this one is keyword-only" (Python's bare `*`
        // keyword_separator and `*args` list_splat_pattern — both make positional calls to later params
        // impossible). Drives the primitive-obsession detector's parameter-swap-risk suppression. Empty
        // for languages with no such enforcement mechanism.
        KeywordOnlyBoundaryTypes: NodeType list
        // What to suggest in place of a naked primitive to fix a swap-risk violation, phrased in this
        // language's own idiom (Python: NewType/dataclass, TS: branded/nominal type, F#: single-case union).
        DistinctTypeAdvice: string
        // How to label a positional boolean literal at the call site, as an imperative clause in this
        // language's own idiom (Python: a keyword argument, Rust: a named local or constant). Completes
        // the opaque-boolean message, so it must never name syntax the language does not have.
        BooleanLabelAdvice: string
        // Normalize direct equality operands; unrelated or unsupported syntax yields no pairs.
        GetEqualityComparisons: Node -> EqualityComparison list
        // Given a node, if it is a match/switch that dispatches on a simple variable and carries one
        // or more string-literal case patterns, returns the scrutinee variable node and the
        // string-literal case-pattern nodes. None otherwise (not a match on a simple variable, or no
        // string-literal cases). Drives the primitive-obsession detector's stringly-typed control-flow
        // check for the idiomatic match/switch dispatch form (F#'s `match x with | "a" -> ... | "b" -> ...
        //`). Always None for languages whose match/switch is already captured by GetEqualityComparisons
        // or that have no string-dispatch construct.
        GetMatchStringCases: Node -> (Node * Node list) option
        // Where string literals sit inside match/switch case patterns (Rust match arms, TS/C# switch cases,
        // Python case clauses, Kotlin when entries, F# rules, Erlang case clauses). Drives the
        // magic-string detector's case-pattern decision point. noCasePatterns for grammars without
        // string dispatch (C++, whose switch requires integral or enum values).
        CasePatterns: CasePatternSyntax
        // Where a string literal is the key argument of a map-style `.get("key")` method call. Drives
        // the magic-string detector's key-lookup decision point alongside SubscriptNodeTypes. None for
        // grammars whose idiomatic key lookup is already a subscript or indexer (C#, C++), a module
        // function (F#'s Map.find, Erlang's maps:get), or absent.
        KeyLookups: KeyLookupSyntax option
        // Given a node, returns every 'variable in (literal, ...)' membership check it directly represents
        // as { left; values } pairs. Empty for languages with no direct equivalent (TS's `.includes()` is
        // a call expression; F# has none) — those still accumulate distinct literals via GetEqualityComparisons.
        GetMembershipComparisons: Node -> MembershipComparison list
        // Whether this literal can be used as a case/pattern value by the language's match-like
        // construct. This is narrower than the detector-wide literal types: C++ equality checks can
        // compare strings and floats even though neither is valid in a switch case.
        IsMatchCaseLiteral: Node -> bool
        // Given an if-statement/if-expression node, returns the elif-like nodes chained directly onto it
        // (Python's elif_clause, F#'s elif_expression, both flat siblings of the top if-node) — empty for
        // grammars with no flat elif node (TypeScript, where `else if` parses as an if_statement nested in
        // else_clause, and the match-opportunity detector walks that nesting itself).
        GetElseIfBranches: Node -> Node list
        // Node types where a literal sits in a collection index/key position, e.g. `d["key"]`/`arr[0]`
        // (subscript/subscript_expression). Drives the magic-string detector's "dict/object key lookup"
        // decision point and the magic-number detector's index exemption. Empty for grammars with no direct
        // subscript node (F#, which indexes via `.[i]`).
        SubscriptNodeTypes: NodeType list
        // Whether this string literal node itself carries interpolation (an f-string's `interpolation`
        // child in Python) or is otherwise involved in %-style / .format() formatting — either is evidence
        // the string isn't a bare magic value. Always false for grammars where an interpolated string never
        // shares StringLiteral's node type (TS template literals parse as `template_string`).
        IsFormattedOrInterpolatedString: Node -> bool
        // Whether this node is the default-value operand of an optional parameter (Python's
        // default_parameter/typed_default_parameter, TS's optional_parameter) — exempts it from
        // magic-number flagging.
        IsDefaultParameterValue: Node -> bool
        // Whether a numeric token describes syntax rather than a runtime value (Erlang's
        // function arity in `name/2`, for example). Such tokens are not magic numbers.
        IsStructuralNumber: Node -> bool
        // Return the grammar-normalized numeric text for parsing; the reported literal keeps its
        // original spelling. Rust type suffixes are syntax, not part of the numeric value.
        NumericLiteralText: Node -> string
        // Whether this node is a boolean literal (Python/TS true/false, F#'s const node wrapping a bool
        // child). Drives the opaque-boolean-literal detector; deliberately narrower than the rule's own
        // stated scope (which also floats flag-like bare 0/1 as a future option).
        IsBooleanLiteral: Node -> bool
        // Given a node for which IsBooleanLiteral is true, whether it sits as a direct, unlabeled positional
        // argument in a call — i.e. not a keyword argument (Python `retries=True`), not an object-literal
        // field (TS `{ retries: true }`), not F#'s named-argument syntax (`retries = true`), and not simply
        // unrelated to any call (`let ok = true`). Each language encodes "labeled" differently, so the check
        // lives here rather than in the detector.
        IsPositionalCallArgument: Node -> bool
        // Given a node for which IsPositionalCallArgument is true, whether it is the call's only argument.
        // The opaque-boolean detector leaves a sole argument alone: the callee name is its only possible
        // label, and syntax cannot tell `setVisible(true)` from `configure(true)`. Labeled arguments
        // count as arguments, and so does each curried F# argument.
        IsSoleCallArgument: Node -> bool
        // Whether this ancestor node is explicitly marked by the language as a compile-time constant (Kotlin's
        // `const val`), as opposed to merely sitting at module scope. Stronger, scope-independent signal —
        // exempts magic-number flagging even nested inside a class/companion object. Always false for languages
        // with no such marker (Python, TS, F#), which rely on the module-scope heuristic alone. Called on every
        // ancestor while walking up from the literal (not just ones matching nodeTypes.Assignment).
        IsExplicitConstant: Node -> bool
        // Given an import node, preserves both its dependency source and the names it introduces locally.
        // Coherence uses these separately: source count measures dependency breadth; bindings/open forms
        // measure local vocabulary and scope pollution.
        ImportInfo: Node -> ImportInfo list
        // Whether an import only assembles a public facade rather than supplying local implementation.
        // The filename is available for languages whose facade convention depends on the file role.
        IsReExport: string -> Node -> bool
        // Whether an import statement only brings in types that compilation erases. This identifies the
        // statement only; whether it counts toward import signals is project policy.
        IsTypeOnlyImport: Node -> bool
        // Whether a normalized import source names the language's standard library. Dependency breadth
        // leaves these out: they are the platform every file stands on, not coupling the project chose.
        IsStandardLibraryImport: string -> bool
        // Node types that open a named module scope inside a file. Free functions are judged per such
        // scope, because a named module is a grouping the author already made.
        ModuleScopeTypes: NodeType list
        // Whether a node introduces a class-like scope for the file-coherence detector's
        // class-relatedness check — methods nested inside one are grouped by their enclosing class
        // instead of counted as free-standing functions. A predicate is required because C++ uses the
        // same class_specifier/struct_specifier node types for definitions and forward declarations.
        IsClassDefinition: Node -> bool
        // Whether a class callable has no instance receiver. God-class scoring intentionally excludes
        // all-static classes because they are namespaces of functions, not stateful object responsibilities.
        IsStaticMethod: Node -> bool
        // Given a class-definition node, returns its declared name, or None if it can't be determined. Always
        // called with a node for which IsClassDefinition returns true.
        GetClassName: Node -> string option
        // Given a class-definition node, returns the names of every class it directly extends/implements, as
        // written in source (not resolved against imports). Used two ways by checkClassRelatedness: linked
        // directly if one's base is the other's name; linked as siblings if they share a base name in common.
        GetBaseClassNames: Node -> string list
        // Parse a narrow validator body into facts shared by the domain-refinement detector.
        GetGuardedValidation: FunctionHead -> GuardedValidation option
    }
