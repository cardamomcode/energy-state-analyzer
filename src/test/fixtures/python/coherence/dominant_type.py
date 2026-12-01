# Thirteen functions over nine types; ten of them work on Ledger, which makes the file one module.


def open(ledger: Ledger, item: Invoice) -> Invoice:
    return item


def close(ledger: Ledger, item: Badge) -> Badge:
    return item


def audit(ledger: Ledger, item: Thread) -> Thread:
    return item


def freeze(ledger: Ledger, item: Sample) -> Sample:
    return item


def merge(ledger: Ledger, item: Release) -> Release:
    return item


def split(ledger: Ledger, item: Cursor) -> Cursor:
    return item


def rename(ledger: Ledger, item: Token) -> Token:
    return item


def archive(ledger: Ledger, item: Parcel) -> Parcel:
    return item


def restore(ledger: Ledger) -> Ledger:
    return ledger


def price(ledger: Ledger) -> Ledger:
    return ledger


def label(count: int) -> int:
    return count


def weigh(count: int) -> int:
    return count


def route(count: int) -> int:
    return count
