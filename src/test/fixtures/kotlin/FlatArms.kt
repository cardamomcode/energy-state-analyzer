// A `when` whose entries each name a case and hand over is a table: its flat entries are one outcome.

// clean — complexity 1: twelve flat entries, among them a call, a construction, and a wrapped call
fun cleanLookupTable(kind: Kind): Any? {
    return when (kind) {
        Kind.ALPHA -> "alpha"
        Kind.BRAVO -> label(kind)
        Kind.CHARLIE -> Short("c")
        Kind.DELTA -> {
            label(kind)
        }
        Kind.ECHO -> "echo"
        Kind.FOXTROT -> "foxtrot"
        Kind.GOLF -> "golf"
        Kind.HOTEL -> "hotel"
        Kind.INDIA -> "india"
        Kind.JULIET -> "juliet"
        Kind.KILO -> "kilo"
        else -> null
    }
}

// flagged — complexity 12: every entry has two steps, so every entry is an outcome
fun flaggedWorkingEntries(kind: Kind): String {
    return when (kind) {
        Kind.ALPHA -> {
            val text = label(kind)
            trim(text)
        }
        Kind.BRAVO -> {
            val text = label(kind)
            trim(text)
        }
        Kind.CHARLIE -> {
            val text = label(kind)
            trim(text)
        }
        Kind.DELTA -> {
            val text = label(kind)
            trim(text)
        }
        Kind.ECHO -> {
            val text = label(kind)
            trim(text)
        }
        Kind.FOXTROT -> {
            val text = label(kind)
            trim(text)
        }
        Kind.GOLF -> {
            val text = label(kind)
            trim(text)
        }
        Kind.HOTEL -> {
            val text = label(kind)
            trim(text)
        }
        Kind.INDIA -> {
            val text = label(kind)
            trim(text)
        }
        Kind.JULIET -> {
            val text = label(kind)
            trim(text)
        }
        Kind.KILO -> {
            val text = label(kind)
            trim(text)
        }
        else -> {
            val text = label(kind)
            trim(text)
        }
    }
}

// flagged — complexity 12: without a subject every entry is a condition to evaluate, as in an `if` chain
fun flaggedConditions(size: Int): String {
    return when {
        isAlpha(size) -> "alpha"
        isBravo(size) -> "bravo"
        isCharlie(size) -> "charlie"
        isDelta(size) -> "delta"
        isEcho(size) -> "echo"
        isFoxtrot(size) -> "foxtrot"
        isGolf(size) -> "golf"
        isHotel(size) -> "hotel"
        isIndia(size) -> "india"
        isJuliet(size) -> "juliet"
        isKilo(size) -> "kilo"
        else -> "lima"
    }
}
