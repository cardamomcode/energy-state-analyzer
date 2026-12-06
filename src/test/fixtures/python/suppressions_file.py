"""A file-wide directive covers nesting findings on every line."""

# esa-ignore-file: nesting


def first(a, b, c, d, e):
    """Suppressed by the file-wide directive."""
    if a:
        if b:
            if c:
                if d:
                    if e:
                        return 1
    return 0


def second(a, b, c, d, e):
    """Suppressed by the same directive."""
    if a:
        if b:
            if c:
                if d:
                    if e:
                        return 1
    return 0
