using System.Diagnostics.CodeAnalysis;

static class ParameterModifiers
{
    static void Swap(ref int left, ref int right)
    {
        (left, right) = (right, left);
    }

    static string Join([NotNull] string head, [NotNull] string tail)
    {
        return head + tail;
    }
}
