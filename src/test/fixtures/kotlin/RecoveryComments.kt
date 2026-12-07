// A comment is not a statement: commenting a `try` body does not make it a broad protected scope.

// Negative: two protected statements of nine; the twelve comment lines are not counted.
fun commentedBoundary() {
    load(); parse(); check(); plan(); apply(); report()
    try {
        // step 1: why this call is protected
        // step 2: why this call is protected
        // step 3: why this call is protected
        // step 4: why this call is protected
        // step 5: why this call is protected
        // step 6: why this call is protected
        // step 7: why this call is protected
        // step 8: why this call is protected
        // step 9: why this call is protected
        // step 10: why this call is protected
        // step 11: why this call is protected
        // step 12: why this call is protected
        send()
        confirm()
    } catch (error: Exception) {
        recover()
    }
}

// Positive: eight protected statements of ten, counted without the comments.
fun broadBoundary() {
    load()
    try {
        // The whole pipeline sits inside the boundary.
        parse(); check(); plan(); apply()
        /* A block comment is not a statement either. */
        report(); send(); confirm(); archive()
    } catch (error: Exception) {
        recover()
    }
}
