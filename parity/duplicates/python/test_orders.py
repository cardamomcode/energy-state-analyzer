"""A test file: it repeats the total on purpose and is not compared."""

from decimal import Decimal

from billing.rates import rate_for


def expected_total(order, region):
    subtotal = sum(line.price * line.quantity for line in order.lines)
    discount = subtotal * order.discount_rate
    taxable = subtotal - discount
    tax = taxable * rate_for(region)
    return (taxable + tax).quantize(Decimal("0.01"))
