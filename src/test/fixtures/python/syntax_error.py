"""A file with a local syntax error: one finding marks it, and the rest is still analyzed."""


def broken(a, b):
    return a +


def deep(a, b, c, d, e):
    """Still analyzed, because the parser recovers before this function."""
    if a:
        if b:
            if c:
                if d:
                    if e:
                        return 1
    return 0
