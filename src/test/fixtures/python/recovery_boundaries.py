# Error boundaries whose shape must not depend on comments, and `except*` handlers.


# flagged — recovery dominance (medium): 5 of 8 items, however much the body is commented
def commentedRecovery():
    prepare()
    # The comments below describe the work.
    # They are not work themselves,
    # so they are not logical items,
    # and the share of recovery stays
    # five of eight.
    # A sixth comment.
    # A seventh comment.
    # An eighth comment.
    try:
        work0()
        work1()
    except Failure0:
        recover0()
        recover1()
        recover2()
        recover3()
        recover4()


# clean — the handler holds one statement; its comments do not make it recovery-heavy
def commentedHandler():
    prepare()
    try:
        work0()
        work1()
    except Failure0:
        # Nothing to undo here.
        # The caller retries.
        # See the retry policy.
        # And its limits.
        recover0()


# flagged — recovery dominance (medium): an `except*` handler is recovery like any other
def groupHandler():
    prepare()
    try:
        work0()
        work1()
    except* Failure0:
        recover0()
        recover1()
        recover2()
        recover3()
        recover4()
