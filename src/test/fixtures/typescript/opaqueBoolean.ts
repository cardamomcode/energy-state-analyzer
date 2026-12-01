// clean — a sole argument is labeled only by the callee name, which syntax cannot judge
function cleanSoleBoolean() {
    configure(true);
    widget.setVisible(true);
    return Promise.resolve(true);
}

// flagged — opaque boolean
function flaggedPositionalBooleanAmongOthers() {
    process(1, false);
}

// flagged in production; intentional expected values in test files
function flaggedAssertionBoolean() {
    assert.equal(isEnabled(), true);
    assert.equal(isDisabled(), false);
}

// clean — not flagged by opaque boolean
function suppressedObjectLiteralField() {
    process(1, { enabled: true });
}

// clean — not flagged by opaque boolean
function suppressedNonCallUsage() {
    const ok = true;
    return ok;
}
