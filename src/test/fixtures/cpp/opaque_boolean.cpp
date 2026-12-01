// clean — a sole argument is labeled only by the callee name, which syntax cannot judge
void cleanSoleBoolean() {
    configure(true);
    widget.setVisible(true);
}

// flagged — opaque boolean
void flaggedPositionalBooleanAmongOthers() {
    process(1, false);
}

// flagged in production; intentional expected values in test files
void flaggedAssertionBoolean() {
    EXPECT_EQ(isEnabled(), true);
    EXPECT_EQ(isDisabled(), false);
}

// clean — not flagged by opaque boolean
void suppressedLabeledAggregateField() {
    process(1, Settings{.retries = true});
}

// clean — not flagged by opaque boolean
bool suppressedNonCallUsage() {
    bool ok = true;
    return ok;
}
