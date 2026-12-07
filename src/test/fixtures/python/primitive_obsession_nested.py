# A nested function is read as a function of its own, and not again as part of the function
# that holds it.


def make_router():
    # Positive: the comparisons belong to `route`, and are reported once.
    def route(kind):
        if kind == "create":
            return 1
        elif kind == "update":
            return 2
        elif kind == "delete":
            return 3
        return 0

    return route


def make_logger(verbose: bool):
    # Negative: the branch tests the nested function's own `verbose`, so the outer boolean
    # selects no path.
    def log(verbose):
        if verbose:
            return "loud"
        return "quiet"

    return log


def make_filter(strict: bool):
    # Positive: a lambda is part of the function that holds it.
    return lambda value: value if strict else None


def outer_and_inner(status):
    # Positive, twice: each function compares its own three strings.
    def inner(status):
        if status == "red" or status == "amber" or status == "green":
            return True
        return False

    if status == "open" or status == "held" or status == "closed":
        return inner
    return None
