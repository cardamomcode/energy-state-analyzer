# Thirteen functions over four domain types and five built-in ones; built-ins are not domains.


def open(item: Invoice, amount: str) -> Invoice:
    return item


def close(item: Badge, amount: int) -> Badge:
    return item


def audit(item: Thread, amount: float) -> Thread:
    return item


def freeze(item: Sample, amount: bool) -> Sample:
    return item


def merge(item: Invoice, amount: bytes) -> Invoice:
    return item


def split(item: Badge, amount: str) -> Badge:
    return item


def rename(item: Thread, amount: int) -> Thread:
    return item


def archive(item: Sample, amount: float) -> Sample:
    return item


def restore(item: Invoice, amount: bool) -> Invoice:
    return item


def price(item: Badge, amount: bytes) -> Badge:
    return item


def label(amount: str) -> int:
    return amount


def weigh(amount: int) -> float:
    return amount


def route(amount: float) -> bool:
    return amount
