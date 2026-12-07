# flagged — the caller picks one of two behaviors with a bare True/False
def flaggedFlagArgument(report: str, verbose: bool):
    if verbose:
        return report + details(report)
    return report


# flagged — a negated test is still a direct branch on the flag
def flaggedNegatedFlag(order: str, notify: bool = False):
    if not notify:
        return order
    return send(order)


# flagged — a conditional expression selects by the flag
def flaggedConditionalExpressionFlag(amount: int, rounded: bool):
    return round(amount) if rounded else amount


# clean — the boolean is stored, not used to select a code path
def cleanStoredBoolean(widget: dict, visible: bool):
    widget["visible"] = visible
    return widget


# clean — the boolean is passed on to another callee
def cleanForwardedBoolean(report: str, verbose: bool):
    return render(report, verbose=verbose)


# clean — a keyword-only flag is named at every call site
def cleanKeywordOnlyFlag(report: str, *, verbose: bool):
    if verbose:
        return report + details(report)
    return report


# flagged — a negation written as a call, with nested parentheses, still tests the flag
def flaggedTightNegation(order: str, notify: bool):
    if not(notify):
        return order
    return send(order)


# clean — the condition calls something of the parameter's name; it does not test the parameter
def cleanCalledName(report: str, verbose: bool):
    if verbose():
        return report + details(report)
    return report
