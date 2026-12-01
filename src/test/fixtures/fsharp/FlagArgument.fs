module FlagArgument

// flagged — the caller picks one of two behaviors with a bare true/false
let flaggedFlagArgument (report: string) (verbose: bool) =
    if verbose then report + details report else report

// flagged — a negated test is still a direct branch on the flag
let flaggedNegatedFlag (order: string) (notify: bool) =
    if not notify then order else send order

// flagged — a conditional expression selects by the flag
let flaggedConditionalExpressionFlag (amount: float) (rounded: bool) =
    if rounded then round amount else amount

// clean — the boolean is stored, not used to select a code path
let cleanStoredBoolean (widget: Widget) (visible: bool) = { widget with Visible = visible }

// clean — the boolean is passed on to another callee
let cleanForwardedBoolean (report: string) (verbose: bool) = render report verbose
