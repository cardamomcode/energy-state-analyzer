// clean — not flagged by magic string
fun cleanValues(name: String, config: Map<String, Int>): Pair<String, Int?> {
    val message = "user $name not found"
    println("something went wrong")
    return Pair(message, config["timeout"])
}

// clean — not flagged by magic string
fun cleanInterpolatedKey(config: Map<String, Int>, key: String): Int? {
    return config["${key}_value"]
}

// flagged — magic string
fun flaggedMagicString(status: String): Int {
    if (status == "pending") {
        return 1
    }
    if (status == "pending") {
        return 2
    }
    return 0
}

// flagged — magic string
fun flaggedDictKey(config: Map<String, Int>, other: Map<String, Int>): Int {
    return (config["retries"] ?: 0) + (other["retries"] ?: 0)
}

// flagged — magic string
fun flaggedCasePattern(event: String, other: String): Int {
    val first = when (event) {
        "started" -> 1
        else -> 0
    }
    return first + when (other) {
        "stopped", "started" -> 1
        else -> 0
    }
}

// clean — not flagged by magic string
fun cleanCaseResult(event: String): String = when (event) {
    "opened" -> "result"
    else -> "result"
}

// flagged — magic string
fun flaggedInequality(status: String, other: String): Boolean = status != "archived" && other !== "archived"

// flagged — magic string
fun flaggedGetKey(config: Map<String, String>, other: Map<String, String>): String? =
    config.get("region") ?: other.get("region")

// flagged — magic string: a safe call still reads as a key lookup
fun flaggedSafeGetKey(config: Map<String, String>?, other: Map<String, String>?): String? =
    config?.get("tenant") ?: other?.get("tenant")

// clean — not flagged by magic string: URLs, paths, free functions, and extra arguments are not key lookups
fun cleanGetNonKey(client: Client, cache: Cache) {
    client.get("https://example.com/health")
    client.get("https://example.com/health")
    client.get("/api/status")
    client.get("/api/status")
    get("zone")
    get("zone")
    cache.get("tier", load)
    cache.get("tier", load)
}

// flagged — magic string: a multiline string is the same string as a plain one
fun flaggedMultiline(mode: String, other: String): Boolean =
    mode == """tripled""" || other == "tripled"

// clean — not flagged by magic string; a multiline string with an interpolation is a template
fun cleanMultilineTemplate(mode: String, other: String, name: String): Boolean =
    mode == """hello $name""" || other == """hello $name"""
