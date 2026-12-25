"""Refunds: the third of the three modules."""

from decimal import Decimal

from billing.rates import rate_for


def refund_total(refund, area):
    amount = sum(entry.price * entry.quantity for entry in refund.entries)
    reduction = amount * refund.reduction_rate
    remaining = amount - reduction
    duty = remaining * rate_for(area)
    return (remaining + duty).quantize(Decimal("0.01"))


def approve_refund(refund, session, audit):
    if refund.is_settled():
        return None
    user = session.authenticate(refund.customer)
    session.check_quota(user, refund.entries)
    audit.record(user, "approve", refund.reference)
    refund.settle(user)
    return refund.reference


def handle(request, session, audit, clock, limits):
    refund = request.refund
    limits.check(refund.reference)
    return approve_refund(refund, session, audit)
