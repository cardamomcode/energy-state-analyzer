// flagged — the caller picks one of two behaviors with a bare true/false
fun flaggedFlagArgument(report: String, verbose: Boolean): String {
    if (verbose) {
        return report + details(report)
    }
    return report
}

// flagged — a negated test is still a direct branch on the flag
fun flaggedNegatedFlag(order: String, notify: Boolean): String {
    if (!notify) {
        return order
    }
    return send(order)
}

// flagged — a conditional expression selects by the flag
fun flaggedConditionalExpressionFlag(amount: Double, rounded: Boolean): Double {
    return if (rounded) round(amount) else amount
}

// clean — the boolean is stored, not used to select a code path
fun cleanStoredBoolean(widget: Widget, visible: Boolean): Widget {
    widget.visible = visible
    return widget
}

// clean — the boolean is passed on to another callee
fun cleanForwardedBoolean(report: String, verbose: Boolean): String {
    return render(report, verbose = verbose)
}
