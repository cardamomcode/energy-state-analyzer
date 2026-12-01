class FlagArguments
{
    // flagged — the caller picks one of two behaviors with a bare true/false
    static string FlaggedFlagArgument(string report, bool verbose)
    {
        if (verbose)
        {
            return report + Details(report);
        }
        return report;
    }
}

class NegatedFlags
{
    // flagged — a negated test is still a direct branch on the flag
    static string FlaggedNegatedFlag(string order, bool notify = false)
    {
        if (!notify)
        {
            return order;
        }
        return Send(order);
    }
}

class ConditionalFlags
{
    // flagged — a conditional expression selects by the flag
    static double FlaggedConditionalExpressionFlag(double amount, bool rounded) =>
        rounded ? Math.Round(amount) : amount;
}

class StoredBooleans
{
    // clean — the boolean is stored, not used to select a code path
    static Widget CleanStoredBoolean(Widget widget, bool visible)
    {
        widget.Visible = visible;
        return widget;
    }
}

class ForwardedBooleans
{
    // clean — the boolean is passed on to another callee
    static string CleanForwardedBoolean(string report, bool verbose) => Render(report, verbose: verbose);
}
