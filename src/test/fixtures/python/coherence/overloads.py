# One overloaded function and five others: fifteen `def`s, six responsibilities.
from typing import overload


@overload
def compose(): ...
@overload
def compose(fn1): ...
@overload
def compose(fn1, fn2): ...
@overload
def compose(fn1, fn2, fn3): ...
@overload
def compose(fn1, fn2, fn3, fn4): ...
@overload
def compose(fn1, fn2, fn3, fn4, fn5): ...
@overload
def compose(fn1, fn2, fn3, fn4, fn5, fn6): ...
@overload
def compose(fn1, fn2, fn3, fn4, fn5, fn6, fn7): ...
@overload
def compose(fn1, fn2, fn3, fn4, fn5, fn6, fn7, fn8): ...
def compose(*fns):
    def composed(value):
        for fn in fns:
            value = fn(value)
        return value

    return composed


def read_invoice(path):
    return open(path).read()


def price_order(order):
    return order.total


def render_badge(user):
    return user.name


def schedule_visit(day):
    return day


def archive_thread(thread):
    return thread.close()
