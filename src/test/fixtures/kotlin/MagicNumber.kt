const val MAX_RETRIES = 5

@VisibleForTesting const val MAX_ANNOTATED_RETRIES = 7

// clean — not flagged by magic number
fun cleanCommonValues(x: Int): Int {
    val total = x * 1
    return total + 0
}

// flagged — magic number
fun flaggedMagicNumbers(price: Double): Double {
    var total = price * 1.08
    if (total > 50) {
        total += 15.75
    }
    return total
}

// clean — not flagged by magic number
fun exemptIndexAndDefault(arr: IntArray, weight: Int = 42): Int {
    val first = arr[0]
    return first + weight
}

// clean — not flagged by magic number
fun cleanNegativeValue(flag: Boolean): Int {
    if (flag) {
        return -1
    }
    return 1
}

class Limits {
    companion object {
        const val MAX_PATH_LENGTH = 255
        const val MAX_PARAMETERS_COUNT = 10
    }
}

// clean — not flagged by magic number: each enum entry names its value
enum class LimitsStatus(val code: Long) {
    Good(0x0),
    Uncertain(0x40000000),
    Bad(code = 0x80000000) {
        // flagged — magic number inside an enum entry's member
        override fun retries(): Int = 7
    };

    open fun retries(): Int = 0
}
