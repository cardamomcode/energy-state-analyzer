// flagged — the caller picks one of two behaviors with a bare true/false
function flaggedFlagArgument(report: string, verbose: boolean): string {
    if (verbose) {
        return report + details(report);
    }
    return report;
}

// flagged — a negated test is still a direct branch on the flag
function flaggedNegatedFlag(order: string, notify: boolean): string {
    if (!notify) {
        return order;
    }
    return send(order);
}

// flagged — a conditional expression selects by the flag
function flaggedConditionalExpressionFlag(amount: number, rounded: boolean): number {
    return rounded ? Math.round(amount) : amount;
}

// clean — the boolean is stored, not used to select a code path
function cleanStoredBoolean(widget: Widget, visible: boolean): Widget {
    widget.visible = visible;
    return widget;
}

// clean — the boolean is passed on to another callee
function cleanForwardedBoolean(report: string, verbose: boolean): string {
    return render(report, { verbose });
}
