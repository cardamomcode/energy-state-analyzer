class CleanStrings
{
    // clean — not flagged by magic string
    static string CleanValues(string name) => "user " + name;

    // clean — not flagged by magic string
    static string CleanCaseResult(string evt) => evt switch
    {
        "opened" => "result",
        _ => "result",
    };
}

class FlaggedStrings
{
    // flagged — magic string
    static int FlaggedMagicString(string status)
    {
        if (status == "pending") return 1;
        if (status == "pending") return 2;
        return 0;
    }

    // flagged — magic string
    static int FlaggedCasePattern(string evt, object other)
    {
        switch (evt)
        {
            case "started": return 1;
        }
        return other is "started" or "stopped" ? 1 : 0;
    }

    // flagged — magic string
    static bool FlaggedInequality(string status, string other) => status != "archived" && other != "archived";
}

class KeyLookupLimitation
{
    // clean — not flagged by magic string; C# looks keys up through indexers (subscripts), so methods are not modeled
    static string CleanKeyLookupLimitation(Dictionary<string, string> config) =>
        config.GetValueOrDefault("region") + config.GetValueOrDefault("region");
}

class Spellings
{
    // flagged — magic string: a verbatim string is the same string as a plain one
    static bool FlaggedVerbatim(string mode, string other) => mode == @"verbatim" || other == "verbatim";

    // flagged — magic string: a raw string is the same string as a plain one
    static bool FlaggedRaw(string mode, string other) => mode == """tripled""" || other == "tripled";

    // clean — not flagged by magic string; an interpolated string is a template
    static bool CleanInterpolated(string mode, string other) => mode == $"templated" || other == $"templated";
}
