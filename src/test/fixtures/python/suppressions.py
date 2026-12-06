"""Suppression directives applied to nesting findings, one behaviour per function."""


def trailing_directive(a, b, c, d, e):
    """A directive after code covers its own line."""
    if a:
        if b:
            if c:
                if d:
                    if e:  # esa-ignore: nesting
                        return 1
    return 0


def standalone_directive(a, b, c, d, e):
    """A directive alone on a line covers the line below it."""
    if a:
        if b:
            if c:
                if d:
                    # esa-ignore: nesting
                    if e:
                        return 1
    return 0


def bare_directive(a, b, c, d, e):
    """A directive without a rule list covers every rule."""
    if a:
        if b:
            if c:
                if d:
                    if e:  # esa-ignore
                        return 1
    return 0


def directive_for_another_rule(a, b, c, d, e):
    """A directive naming another rule leaves the nesting finding in place."""
    if a:
        if b:
            if c:
                if d:
                    if e:  # esa-ignore: complexity
                        return 1
    return 0


def unknown_rule_name(a, b, c, d, e):
    """Misspelled rule names suppress nothing and are reported."""
    if a:
        if b:
            if c:
                if d:
                    if e:  # esa-ignore: nseting, nesting-depth
                        return 1
    return 0


def unused_directive(a):
    """A directive on a line without a finding is reported as unused."""
    if a:  # esa-ignore: nesting
        return 1
    return 0


def directive_beside_another_tool(a, b, c, d, e):
    """A directive with its own marker works beside another tool's comment."""
    if a:
        if b:
            if c:
                if d:
                    if e:  # noqa: E501  # esa-ignore: nesting
                        return 1
    return 0
