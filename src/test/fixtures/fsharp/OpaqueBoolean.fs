module OpaqueBoolean

// clean — a sole argument is labeled only by the callee name, which syntax cannot judge
let cleanSoleBoolean () =
    configure true
    widget.SetVisible(true)
    Ok true

// flagged — opaque boolean
let flaggedPositionalBooleanAmongOthers () = process 1 false

// flagged in production; intentional expected values in test files
let flaggedAssertionBoolean () =
    Assert.Equal(isEnabled (), true)
    Assert.Equal(isDisabled (), false)

// clean — not flagged by opaque boolean
let suppressedNamedArgument () = Processor.Run(1, enabled = true)

// clean — not flagged by opaque boolean
let suppressedNonCallUsage () =
    let ok = true
    ok

// flagged — opaque boolean: a tuple argument written after a space is still an argument
let flaggedSpacedTuple () = setup (5, false)

// clean — not flagged by opaque boolean: a tuple that is not passed to a call
let cleanTupleValue () =
    let pair = (5, false)
    pair
