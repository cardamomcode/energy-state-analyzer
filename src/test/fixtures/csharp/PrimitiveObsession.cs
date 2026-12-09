class CleanPrimitiveExamples
{
    // clean — not flagged by primitive obsession
    static string CleanDistinctTypes(string name, int age) => name;
}

class SwapRiskExamples
{
    // flagged — primitive obsession
    static int FlaggedSwapRisk(int x, int y) => x + y;
}

class StringlyTypedExamples
{
    // flagged — primitive obsession (low)
    static int FlaggedStringlyTyped(string status)
    {
        if (status == "pending") return 1;
        if (status == "active") return 2;
        if (status == "closed") return 3;
        return 0;
    }
}

class InequalityChecks
{
    // clean — not flagged by primitive obsession: inequality excludes values instead of choosing a state
    static int CleanInequalityChecks(string status) =>
        status != "draft" && status != "review" && status != "final" ? 1 : 0;
}

static class ExtensionMethods
{
    // clean — not flagged by primitive obsession: a call writes the receiver in front of the dot
    static string CleanExtensionReceiver(this string text, string suffix) => text + suffix;

    // flagged — primitive obsession (swap risk): the two arguments after the receiver are a pair
    static string FlaggedAfterReceiver(this string text, string prefix, string suffix) => prefix + text + suffix;

    // clean — not flagged by primitive obsession: a boolean receiver is not a positional boolean
    static bool CleanBooleanReceiver(this bool enabled, bool forced) => enabled || forced;

    // flagged — primitive obsession (swap risk): every callback passed here can swap value and index
    static int FlaggedCallbackType(int[] items, Func<int, int, bool> predicate) => items.Length;

    // clean — not flagged by primitive obsession: the callback's parameters differ in type
    static int CleanCallbackType(int[] items, Func<int, string, bool> predicate) => items.Length;
}
