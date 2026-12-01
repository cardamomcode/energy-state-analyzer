class OpaqueBooleans
{
    // flagged — opaque boolean
    static void FlaggedPositionalBooleanAmongOthers() => Process(1, false);
    // flagged in production; intentional expected values in test files
    static void FlaggedAssertionBoolean()
    {
        Assert.Equal(true, IsEnabled());
        Assert.Equal(false, IsDisabled());
    }
    static void Configure(bool value) { }
    static void Process(int value, bool enabled) { }
}

class SoleBooleans
{
    // clean — a sole argument is labeled only by the callee name, which syntax cannot judge
    static async Task CleanSoleBoolean()
    {
        Configure(true);
        await LoadAsync().ConfigureAwait(false);
    }
}

class LabeledBooleans
{
    // clean — a named argument is labeled at the call site
    static void SuppressedNamedArgument() => Process(1, enabled: false);
}

class NonCallBooleans
{
    // clean — not flagged by opaque boolean
    static bool SuppressedNonCallUsage() => true;
}
