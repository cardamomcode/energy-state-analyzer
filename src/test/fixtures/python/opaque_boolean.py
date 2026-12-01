# clean — a sole argument is labeled only by the callee name, which syntax cannot judge
def cleanSoleBoolean():
    configure(True)
    widget.setVisible(True)


# flagged — opaque boolean
def flaggedPositionalBooleanAmongOthers():
    process(1, False)


# flagged in production; intentional expected values in test files
def flaggedAssertionBoolean():
    assert_equal(is_enabled(), True)
    assert_equal(is_disabled(), False)


# clean — not flagged by opaque boolean
def suppressedKeywordArgument():
    process(1, enabled=True)


# clean — not flagged by opaque boolean
def suppressedNonCallUsage():
    return True
