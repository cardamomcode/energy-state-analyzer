// clean — not flagged by nesting
fun cleanShallowNesting(x: Int): Int {
    if (x > 0) {
        if (x > 10) {
            return x
        }
    }
    return 0
}

// flagged — nesting (medium)
fun flaggedDeepNesting(x: Int): Int {
    if (x > 0) {
        if (x > 1) {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        return x
                    }
                }
            }
        }
    }
    return 0
}

// flagged — nesting (high)
fun flaggedSevereNesting(x: Int): Int {
    if (x > 0) {
        if (x > 1) {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        if (x > 5) {
                            if (x > 6) {
                                return x
                            }
                        }
                    }
                }
            }
        }
    }
    return 0
}

// flagged — nesting
fun flaggedTryNesting(x: Int): Int {
    try {
        try {
            try {
                try {
                    try {
                        return x
                    } catch (e: Exception) {
                        return 0
                    }
                } catch (e: Exception) {
                    return 0
                }
            } catch (e: Exception) {
                return 0
            }
        } catch (e: Exception) {
            return 0
        }
    } catch (e: Exception) {
        return 0
    }
}

// flagged — nesting (medium): a do-while loop is a level like a while loop
fun flaggedDoWhileNesting(start: Int): Int {
    var x = start
    if (x > 0) {
        do {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        return x
                    }
                }
            }
            x--
        } while (x > 1)
    }
    return 0
}

// flagged — nesting (medium): a when is a level like an if
fun flaggedWhenNesting(kind: String, x: Int): Int {
    when (kind) {
        "deep" -> {
            if (x > 1) {
                if (x > 2) {
                    if (x > 3) {
                        if (x > 4) {
                            return x
                        }
                    }
                }
            }
        }
    }
    return 0
}

// clean — not flagged by nesting: three levels inside a when
fun cleanWhenNesting(kind: String, x: Int): Int {
    when (kind) {
        "shallow" -> {
            if (x > 1) {
                if (x > 2) {
                    if (x > 3) {
                        return x
                    }
                }
            }
        }
    }
    return 0
}
