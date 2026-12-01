// clean — a sole argument is labeled only by the callee name, which syntax cannot judge
fun cleanSoleBoolean() {
    configure(true)
    widget.setVisible(true)
}

// flagged — opaque boolean
fun flaggedPositionalBooleanAmongOthers() {
    process(1, false)
}

// flagged in production; intentional expected values in test files
fun flaggedAssertionBoolean() {
    assertEquals(true, isEnabled())
    assertEquals(false, isDisabled())
}

// clean — not flagged by opaque boolean
fun suppressedNamedArgument() {
    process(1, enabled = true)
}

// clean — not flagged by opaque boolean
fun suppressedNonCallUsage(): Boolean {
    return true
}
