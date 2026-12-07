// A `switch` whose sections each name a case and hand over is a table: its flat sections are one outcome.
class FlatArms
{
    // clean — complexity 1: twelve flat sections, among them a call, a construction, a label that
    // falls through, a wrapped return, and one statement before `break`
    object CleanLookupTable(Kind kind)
    {
        switch (kind)
        {
            case Kind.Alpha:
                return "alpha";
            case Kind.Bravo:
                return Label(kind);
            case Kind.Charlie:
                return new Short("c");
            case Kind.Delta:
            case Kind.Echo: {
                return Label(kind);
            }
            case Kind.Foxtrot:
                Record(kind);
                break;
            case Kind.Golf:
                return "golf";
            case Kind.Hotel:
                return "hotel";
            case Kind.India:
                return "india";
            case Kind.Juliet:
                return "juliet";
            case Kind.Kilo:
                return "kilo";
            default:
                return "lima";
        }
        return null;
    }

    // flagged — complexity 12: every section has two steps, so every section is an outcome
    string FlaggedWorkingSections(Kind kind)
    {
        switch (kind)
        {
            case Kind.Alpha:
                Record(kind);
                return Label(kind);
            case Kind.Bravo:
                Record(kind);
                return Label(kind);
            case Kind.Charlie:
                Record(kind);
                return Label(kind);
            case Kind.Delta:
                Record(kind);
                return Label(kind);
            case Kind.Echo:
                Record(kind);
                return Label(kind);
            case Kind.Foxtrot:
                Record(kind);
                return Label(kind);
            case Kind.Golf:
                Record(kind);
                return Label(kind);
            case Kind.Hotel:
                Record(kind);
                return Label(kind);
            case Kind.India:
                Record(kind);
                return Label(kind);
            case Kind.Juliet:
                Record(kind);
                return Label(kind);
            case Kind.Kilo:
                Record(kind);
                return Label(kind);
            default:
                Record(kind);
                return Label(kind);
        }
    }
}
