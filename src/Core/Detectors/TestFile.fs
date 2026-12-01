// # TestFile
//
// Shared test recognition keeps literal advice and Rust responsibility counts from treating deliberate
// test scaffolding as production design. Filenames use directory segments and word boundaries, not
// arbitrary substrings. Rust inline modules and function attributes provide local test scope without
// hiding production siblings or disabling independent complexity measurements.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Core.Detectors.TestFile

open Energy.Core.TreeSitter
open Energy.Core.LanguageAdapter

/// Split a filename into words on separators and camel-case boundaries for test-file recognition.
///
/// decision: shared test-file recognition used by literal detectors. Recognizes test files by
/// path segment (test/, tests/) and camel-case word boundaries in the filename stem rather than a
/// substring search — names such as latest_pricing.py must still be analyzed.
let private splitIntoWords (text: string) : string list =
    let _, separated =
        text
        |> Seq.fold
            (fun (previous, result) current ->
                let isCamelCaseBoundary =
                    previous
                    |> Option.exists (fun previous ->
                        (System.Char.IsLower previous || System.Char.IsDigit previous)
                        && System.Char.IsUpper current)

                let separator = if isCamelCaseBoundary then " " else ""
                Some current, result + separator + string<char> current)
            (None, "")

    separated.Split([| ' '; '_'; '-'; '.' |])
    |> Array.filter (System.String.IsNullOrWhiteSpace >> not)
    |> Array.toList

/// Recognize test directories and test words at either end of a filename stem.
/// Rust also uses the plural `tests` for test modules in separate files.
let isTestFile (fileName: string) : bool =
    let segments =
        fileName.Replace("\\", "/").Split('/')
        |> Array.filter (System.String.IsNullOrWhiteSpace >> not)

    /// Recognize complete test or tests path segments without case sensitivity.
    let isTestDirectory (segment: string) =
        let normalized = segment.ToLowerInvariant()
        normalized = "test" || normalized = "tests"

    if segments |> Array.exists isTestDirectory then
        true
    else
        let baseName = segments |> Array.tryLast |> Option.defaultValue ""
        let extensionStart = baseName.LastIndexOf('.')

        let stem =
            if extensionStart > 0 then
                baseName.Substring(0, extensionStart)
            else
                baseName

        let isRustFile = baseName.EndsWith(".rs", System.StringComparison.OrdinalIgnoreCase)

        /// Recognize test words, allowing plural tests for Rust filenames.
        let isTestWord word =
            word = "test" || (isRustFile && word = "tests")

        match splitIntoWords stem |> List.map _.ToLowerInvariant() with
        | first :: _ when isTestWord first -> true
        | words -> words |> List.tryLast |> Option.exists isTestWord

/// Recognize exactly a direct cfg(test) attribute, excluding negations, features, and compound
/// configurations.
let private isCfgTestAttribute (node: Node) : bool =
    if nodeType node <> NodeType "attribute_item" then
        false
    else
        match nodeNamedChildren node with
        | [ attribute ] ->
            match nodeNamedChildren attribute with
            | [ name; arguments ] when nodeText name = "cfg" ->
                match nodeNamedChildren arguments with
                | [ test ] -> nodeType test = NodeType "identifier" && nodeText test = "test"
                | _ -> false
            | _ -> false
        | _ -> false

/// Search consecutive preceding attribute siblings for cfg(test), stopping at the first non-attribute or
/// missing sibling.
let rec private hasCfgTestAttribute (previous: Node option) : bool =
    match previous with
    | Some attribute when nodeType attribute = NodeType "attribute_item" ->
        isCfgTestAttribute attribute
        || hasCfgTestAttribute (nodePreviousNamedSibling attribute)
    | _ -> false

/// Recognize Rust inline test modules without hiding production siblings in the same file.
///
/// decision: a `mod tests` name or direct `#[cfg(test)]` attribute marks only that module's
/// subtree as test code; a feature named "test" and `cfg(not(test))` do not imply test-only code.
let isRustTestModule (language: LanguageAdapter) (node: Node) : bool =
    if language.Id <> "rust" || nodeType node <> NodeType "mod_item" then
        false
    else
        let namedAsTest =
            nodeField "name" node
            |> Option.exists (fun name -> isTestFile (nodeText name + ".rs"))

        namedAsTest || hasCfgTestAttribute (nodePreviousNamedSibling node)

/// Recognize a Rust function marked as a test or compiled only for tests.
let private isRustTestFunction (node: Node) : bool =
    /// Recognize direct test, tokio::test, or async_std::test attribute names.
    let isTestAttribute attribute =
        if nodeType attribute <> NodeType "attribute_item" then
            false
        else
            match nodeNamedChildren attribute with
            | [ body ] ->
                match nodeNamedChildren body with
                | [ name ] -> List.contains (nodeText name) [ "test"; "tokio::test"; "async_std::test" ]
                | _ -> false
            | _ -> false

    /// Search consecutive preceding attributes for a supported test marker or cfg(test).
    let rec hasTestAttribute previous =
        match previous with
        | Some attribute when nodeType attribute = NodeType "attribute_item" ->
            isCfgTestAttribute attribute
            || isTestAttribute attribute
            || hasTestAttribute (nodePreviousNamedSibling attribute)
        | _ -> false

    nodeType node = NodeType "function_item"
    && hasTestAttribute (nodePreviousNamedSibling node)

/// Recognize a node inside a Rust inline test module or test-marked function of a production file.
let isRustInlineTestCode (language: LanguageAdapter) (node: Node) : bool =
    /// Check this node and its ancestors for a test-only module or function boundary.
    let rec inTestScope current =
        isRustTestModule language current
        || isRustTestFunction current
        || (nodeParent current |> Option.exists inTestScope)

    language.Id = "rust" && inTestScope node

/// Recognize Rust test code: anything in a test file, or inline test code in a production file.
///
/// decision: tests exercise production responsibilities rather than adding new ones, so they stay
/// out of the file responsibility count. This check does not remove test callables from the
/// per-function complexity detectors.
let isRustTestCode (language: LanguageAdapter) (fileName: string) (node: Node) : bool =
    language.Id = "rust"
    && (isTestFile fileName || isRustInlineTestCode language node)
