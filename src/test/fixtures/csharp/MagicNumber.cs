class CleanCommonNumbers
{
    const int MaxRetries = 5;
    // clean — not flagged by magic number
    static int CleanCommonValues(int x) => x * 1;
}

class CleanNegativeNumbers
{
// clean — not flagged by magic number
    static int CleanNegativeValue(bool flag) => flag ? -1 : 1;
}

class FlaggedNumbers
{
    // flagged — magic number
    static double FlaggedMagicNumbers(double price)
    {
        double total = price * 1.08;
        return total > 50 ? total + 15.75 : total;
    }
}

// clean — not flagged by magic number: each enum member names its value
public enum StatusCode : uint
{
    Good = 0x0,
    Uncertain = 0x40000000,
    Bad = 1u << 31,
}
