"""Invoices: the second of the three modules."""

from decimal import Decimal

from billing.rates import rate_for


def invoice_total(invoice, country):
    # The same work as `order_total`, with every name changed.
    net = sum(item.price * item.quantity for item in invoice.items)
    rebate = net * invoice.rebate_rate
    base = net - rebate
    vat = base * rate_for(country)
    return (base + vat).quantize(Decimal("0.01"))


def send_invoice(invoice, session, audit, mailer):
    letter = mailer.compose(invoice)
    user = session.authenticate(invoice.customer)
    session.check_quota(user, invoice.items)
    audit.record(user, "send", invoice.number)
    mailer.send(letter, user.address)
    return letter


def handle(request, session, audit, clock, limits):
    if clock.is_closed(request.period):
        raise limits.closed(request.period)
    return send_invoice(request.invoice, session, audit, request.mailer)


def invoice_total_checked(invoice, country):
    # Looks like the totals, but uses `net` where they use the discounted amount: no copy.
    net = sum(item.price * item.quantity for item in invoice.items)
    rebate = net * invoice.rebate_rate
    base = net - rebate
    vat = net * rate_for(country)
    return (base + vat).quantize(Decimal("0.01"))
