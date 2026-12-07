# A `match` whose cases each name a case and hand over is a table: its flat cases are one outcome.


# clean — complexity 1: twelve flat cases, among them a call, a construction, and parentheses
def clean_lookup_table(kind):
    match kind:
        case Kind.ALPHA:
            return "alpha"
        case Kind.BRAVO:
            return label(kind)
        case Kind.CHARLIE:
            return Short("c")
        case Kind.DELTA:
            return (label(kind))
        case Kind.ECHO:
            return "echo"
        case Kind.FOXTROT:
            return "foxtrot"
        case Kind.GOLF:
            return "golf"
        case Kind.HOTEL:
            return "hotel"
        case Kind.INDIA:
            return "india"
        case Kind.JULIET:
            return "juliet"
        case Kind.KILO:
            return "kilo"
        case _:
            return None


# flagged — complexity 12: every case has two steps, so every case is an outcome
def flagged_working_cases(kind):
    match kind:
        case Kind.ALPHA:
            text = label(kind)
            return trim(text)
        case Kind.BRAVO:
            text = label(kind)
            return trim(text)
        case Kind.CHARLIE:
            text = label(kind)
            return trim(text)
        case Kind.DELTA:
            text = label(kind)
            return trim(text)
        case Kind.ECHO:
            text = label(kind)
            return trim(text)
        case Kind.FOXTROT:
            text = label(kind)
            return trim(text)
        case Kind.GOLF:
            text = label(kind)
            return trim(text)
        case Kind.HOTEL:
            text = label(kind)
            return trim(text)
        case Kind.INDIA:
            text = label(kind)
            return trim(text)
        case Kind.JULIET:
            text = label(kind)
            return trim(text)
        case Kind.KILO:
            text = label(kind)
            return trim(text)
        case _:
            text = label(kind)
            return trim(text)


# clean — complexity 4: ten flat cases, a guarded case, and a case with a decision of its own
def clean_mostly_flat(kind, ready):
    match kind:
        case Kind.ALPHA:
            return "alpha"
        case Kind.BRAVO:
            return "bravo"
        case Kind.CHARLIE:
            return "charlie"
        case Kind.DELTA:
            return "delta"
        case Kind.ECHO:
            return "echo"
        case Kind.FOXTROT:
            return "foxtrot"
        case Kind.GOLF:
            return "golf"
        case Kind.HOTEL:
            return "hotel"
        case Kind.INDIA:
            return "india"
        case Kind.JULIET:
            return "juliet"
        case Kind.KILO if ready:
            return "kilo"
        case _:
            return "ready" if ready else "waiting"
