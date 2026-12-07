// A comment is not an item of work: commenting a `try` body does not make it a broad protected
// scope.
module RecoveryComments

// Negative: two protected items of nine; the twelve comment lines are not counted.
let commentedBoundary () =
    load ()
    parse ()
    check ()
    plan ()
    apply ()
    report ()

    try
        // step 1: why this call is protected
        // step 2: why this call is protected
        // step 3: why this call is protected
        // step 4: why this call is protected
        // step 5: why this call is protected
        // step 6: why this call is protected
        // step 7: why this call is protected
        // step 8: why this call is protected
        // step 9: why this call is protected
        // step 10: why this call is protected
        // step 11: why this call is protected
        // step 12: why this call is protected
        send ()
        confirm ()
    with _ ->
        recover ()

// Positive: eight protected items of ten, counted without the comments.
let broadBoundary () =
    load ()

    try
        // The whole pipeline sits inside the boundary.
        parse ()
        check ()
        plan ()
        apply ()
        (* A block comment is not an item either. *)
        report ()
        send ()
        confirm ()
        archive ()
    with _ ->
        recover ()
