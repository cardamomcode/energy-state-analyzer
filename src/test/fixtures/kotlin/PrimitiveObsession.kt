// clean — not flagged by primitive obsession
fun cleanDistinctTypes(name: String, age: Int): String {
    return "$name:$age"
}

// flagged — primitive obsession
fun flaggedSwapRisk(x: Int, y: Int): Int {
    return x + y
}

// flagged — primitive obsession (low)
fun flaggedStringlyTyped(status: String): Int {
    if (status == "pending") {
        return 1
    } else if (status == "active") {
        return 2
    } else if (status == "closed") {
        return 3
    }
    return 0
}

// flagged — boolean blindness
fun flaggedBooleanBlindness(compress: Boolean, notify: Boolean): Boolean {
    return compress && notify
}

// flagged — boolean blindness (non-adjacent)
fun flaggedNonAdjacentBooleanBlindness(compress: Boolean, name: String, notify: Boolean): Boolean {
    return compress && notify && name.isNotEmpty()
}

// clean — not flagged by primitive obsession: inequality excludes values instead of choosing a state
fun cleanInequalityChecks(status: String): Int =
    if (status != "draft" && status != "review" && status != "final") 1 else 0

// flagged — primitive obsession (swap risk): every callback passed here can swap value and index
fun flaggedCallbackType(items: List<Int>, predicate: (Int, Int) -> Boolean): List<Int> =
    items.filterIndexed { index, value -> predicate(value, index) }

// clean — not flagged by primitive obsession: the callback's parameters differ in type
fun cleanCallbackType(items: List<Int>, predicate: (Int, String) -> Boolean): List<Int> =
    items.filter { predicate(it, "") }
