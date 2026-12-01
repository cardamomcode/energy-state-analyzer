// flagged — the caller picks one of two behaviors with a bare true/false
fn flagged_flag_argument(report: String, verbose: bool) -> String {
    if verbose {
        return report.clone() + &details(&report);
    }
    report
}

// flagged — a negated test is still a direct branch on the flag
fn flagged_negated_flag(order: String, notify: bool) -> String {
    if !notify {
        return order;
    }
    send(order)
}

// clean — the boolean is stored, not used to select a code path
fn clean_stored_boolean(mut widget: Widget, visible: bool) -> Widget {
    widget.visible = visible;
    widget
}

// clean — the boolean is passed on to another callee
fn clean_forwarded_boolean(report: String, verbose: bool) -> String {
    render(report, Options { verbose })
}
