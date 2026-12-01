// flagged — the caller picks one of two behaviors with a bare true/false
std::string flaggedFlagArgument(std::string report, bool verbose) {
    if (verbose) {
        return report + details(report);
    }
    return report;
}

// flagged — a negated test is still a direct branch on the flag
std::string flaggedNegatedFlag(std::string order, bool notify) {
    if (!notify) {
        return order;
    }
    return send(order);
}

// flagged — a conditional expression selects by the flag
double flaggedConditionalExpressionFlag(double amount, bool rounded) {
    return rounded ? std::round(amount) : amount;
}

// clean — the boolean is stored, not used to select a code path
Widget cleanStoredBoolean(Widget widget, bool visible) {
    widget.visible = visible;
    return widget;
}

// clean — the boolean is passed on to another callee
std::string cleanForwardedBoolean(std::string report, bool verbose) {
    return render(report, Options{.verbose = verbose});
}
