# Thirteen functions: five that price an order, four that render a badge, four on their own.


def price_order(value):
    return apply_discount(value)


def apply_discount(value):
    return add_tax(value)


def add_tax(value):
    return round_total(value)


def round_total(value):
    return format_total(value)


def format_total(value):
    return value


def render_badge(value):
    return pick_colour(value)


def pick_colour(value):
    return fit_label(value)


def fit_label(value):
    return draw_outline(value)


def draw_outline(value):
    return value


def slugify(value):
    return value


def retry(value):
    return value


def hash_password(value):
    return value


def flatten(value):
    return value
