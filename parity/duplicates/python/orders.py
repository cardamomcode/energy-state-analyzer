"""Orders: one of three modules that were written by copying the one before."""

from decimal import Decimal

from billing.rates import rate_for


def order_total(order, region):
    """A whole function that the other two modules repeat under other names."""
    subtotal = sum(line.price * line.quantity for line in order.lines)
    discount = subtotal * order.discount_rate
    taxable = subtotal - discount
    tax = taxable * rate_for(region)
    return (taxable + tax).quantize(Decimal("0.01"))


def submit_order(order, session, audit):
    """Differs from the others as a whole; the three statements in the middle do not."""
    order.mark_submitted()
    user = session.authenticate(order.customer)
    session.check_quota(user, order.lines)
    audit.record(user, "submit", order.identifier)
    return order.identifier


def handle(request, session, audit, clock, limits):
    """Shares its parameters with the other handlers, and nothing else."""
    return order_total(request.order, request.region)
