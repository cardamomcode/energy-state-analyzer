# clean — not flagged by magic string
def cleanValues(name, config):
    message = f"user {name} not found"
    print("something went wrong")
    return message, config["timeout"]


# clean — not flagged by magic string
def cleanInterpolatedKey(config, key):
    return config[f"{key}_value"]


# flagged — magic string
def flaggedMagicString(status):
    if status == "pending":
        return 1
    if status == "pending":
        return 2
    return 0


# flagged — magic string
def flaggedMembership(status):
    if status in ("queued", "completed"):
        return True
    if status in ("queued", "failed"):
        return True
    return False


# flagged — magic string
def flaggedDictKey(config, other):
    return config["retries"] + other["retries"]


# flagged — magic string
def flaggedCasePattern(event):
    match event:
        case "started":
            return 1
        case ("started", _):
            return 2
    return 0


# clean — not flagged by magic string
def cleanCaseResult(event):
    match event:
        case "opened":
            return "result"
        case _:
            return "result"


# flagged — magic string
def flaggedInequality(status, other):
    return status != "archived" and other != "archived"


# flagged — magic string
def flaggedGetKey(config, other):
    return config.get("region"), other.get("region", "eu")


# clean — not flagged by magic string: URLs, paths, free functions, and extra arguments are not key lookups
def cleanGetNonKey(client, cache):
    client.get("https://example.com/health")
    client.get("https://example.com/health")
    client.get("/api/status")
    client.get("/api/status")
    get("zone")
    get("zone")
    cache.get("tier", "fallback", True)
    cache.get("tier", "fallback", True)
    client.get("users", timeout=cache)
    client.get("users", timeout=cache)
    cache.get("shard", *client)
    cache.get("shard", *client)


# clean — not flagged by magic string: a string in a type annotation names a type, not a key
def cleanForwardReference(
    left: Callable[[Union[int, "Tree[int]"]], int],
) -> Callable[[Union[int, "Tree[int]"]], int]:
    return left


# flagged — magic string: a Literal value and a key read in a call are values, not a type's name
def flaggedValueInAnnotation(
    read: Callable[[Literal["raw"]], bytes],
    write: Callable[[Literal["raw"], bytes], None],
    primary: Annotated[Db, Depends(settings["primary"])],
    replica: Annotated[Db, Depends(settings["primary"])],
) -> None:
    return None
