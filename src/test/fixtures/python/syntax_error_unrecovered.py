"""A file the parser gives up on: the whole tree is an error, so the finding sits at the start."""


def broken(a, b:
    return a


def deep(a, b, c, d, e):
    """Not analyzed: the parser never recovers, so this nesting goes unreported."""
    if a:
        if b:
            if c:
                if d:
                    if e:
                        return 1
    return 0
