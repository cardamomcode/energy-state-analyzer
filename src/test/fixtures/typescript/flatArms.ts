// A `switch` whose cases each name a case and hand over is a table: its flat cases are one outcome.

// clean — complexity 1: twelve flat cases, among them a call, a construction, a label that
// falls through, a wrapped return, and one statement before `break`
function cleanLookupTable(kind: Kind): unknown {
    switch (kind) {
        case Kind.Alpha:
            return "alpha";
        case Kind.Bravo:
            return label(kind);
        case Kind.Charlie:
            return new Short("c");
        case Kind.Delta:
        case Kind.Echo: {
            return label(kind);
        }
        case Kind.Foxtrot:
            record(kind);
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
    return undefined;
}

// flagged — complexity 12: every case has two steps, so every case is an outcome
function flaggedWorkingCases(kind: Kind): string {
    switch (kind) {
        case Kind.Alpha:
            record(kind);
            return label(kind);
        case Kind.Bravo:
            record(kind);
            return label(kind);
        case Kind.Charlie:
            record(kind);
            return label(kind);
        case Kind.Delta:
            record(kind);
            return label(kind);
        case Kind.Echo:
            record(kind);
            return label(kind);
        case Kind.Foxtrot:
            record(kind);
            return label(kind);
        case Kind.Golf:
            record(kind);
            return label(kind);
        case Kind.Hotel:
            record(kind);
            return label(kind);
        case Kind.India:
            record(kind);
            return label(kind);
        case Kind.Juliet:
            record(kind);
            return label(kind);
        case Kind.Kilo:
            record(kind);
            return label(kind);
        default:
            record(kind);
            return label(kind);
    }
}
