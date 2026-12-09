from collections.abc import Callable


# clean — not flagged by primitive obsession
def cleanDistinctTypes(name: str, age: int):
    return f"{name}:{age}"


# flagged — primitive obsession
def flaggedSwapRisk(x: int, y: int):
    return x + y


# flagged — primitive obsession (low)
def flaggedStringlyTyped(status: str):
    if status == "pending":
        return 1
    elif status == "active":
        return 2
    elif status == "closed":
        return 3
    return 0


# flagged — primitive obsession (low)
def flaggedMembershipCheck(status: str):
    if status in ("pending", "active", "closed"):
        return 1
    return 0


# clean — not flagged by primitive obsession
def suppressedKeywordOnly(*, lat: float, lon: float):
    return (lat, lon)


# clean — not flagged by primitive obsession
def suppressedAfterStarArgs(name: str, *args, lat: float, lon: float):
    return (name, args, lat, lon)


# flagged — primitive obsession
def flaggedPartiallyKeywordOnly(x: int, *, y: int):
    return x + y


# flagged — boolean blindness
def flaggedBooleanBlindness(compress: bool, notify: bool):
    return compress and notify


# flagged — boolean blindness (non-adjacent)
def flaggedNonAdjacentBooleanBlindness(compress: bool, name: str, notify: bool):
    return name if compress and notify else ""


# clean — not flagged by primitive obsession: inequality excludes values instead of choosing a state
def cleanInequalityChecks(status: str):
    if status != "draft" and status != "review" and status != "final":
        return 1
    return 0


# flagged — primitive obsession (swap risk): every callback passed here can swap value and index
def flaggedCallbackType(items: list[int], predicate: Callable[[int, int], bool]):
    return [x for i, x in enumerate(items) if predicate(x, i)]


# clean — not flagged by primitive obsession: the callback's parameters differ in type
def cleanCallbackType(items: list[int], predicate: Callable[[int, str], bool]):
    return [x for x in items if predicate(x, "")]
