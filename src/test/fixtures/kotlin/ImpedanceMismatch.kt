// flagged — every caller converts the name in the same way before the lookup
fun flaggedWheelLookup(wheel: Wheel, name: String): Distribution {
    return loadDistribution(wheel, canonicalize(name))
}

fun flaggedLazyLookup(wheel: Wheel, request: Request): Distribution {
    return loadDistribution(wheel, canonicalize(request.name))
}

fun flaggedCachedLookup(cache: Cache, name: String): Distribution {
    val wheel = cache.find(name)
    return loadDistribution(wheel, canonicalize(name))
}

// flagged — every caller passes the same constants, one of them by name
fun flaggedReadSettings(path: String): Store {
    return openStore(path, "readonly", create = false)
}

fun flaggedReadHistory(path: String): Store {
    return openStore(path, "readonly", create = false)
}

fun flaggedReadIndex(root: Root): Store {
    return openStore(root.index, "readonly", create = false)
}

fun cleanWriteJournal(path: String): Store {
    return openStore(path, "append", create = true)
}

// flagged at the definition — the file defines the function, so its only argument counts
fun describe(label: String): String {
    return "[" + label + "]"
}

fun flaggedHeading(title: String): String {
    return describe(title.trim())
}

fun flaggedFooter(note: String): String {
    return describe(note.trim())
}

fun flaggedCaption(figure: Figure): String {
    return describe(figure.caption.trim())
}

// clean — the callers convert in different ways
fun cleanEncoded(store: Store, record: Record) {
    saveRecord(store, encode(record))
}

fun cleanCompressed(store: Store, record: Record) {
    saveRecord(store, compress(record))
}

fun cleanPlain(store: Store, record: Record) {
    saveRecord(store, record)
}

// clean — two calls are too few to agree
fun cleanFirstOfTwo(queue: Queue, job: Job) {
    enqueue(queue, serialize(job))
}

fun cleanSecondOfTwo(queue: Queue, job: Job) {
    enqueue(queue, serialize(job))
}

// clean — the only argument of a function defined elsewhere: composing, not adapting
fun cleanComposed(first: Item, second: Item, third: Item): List<Wrapped> {
    return listOf(wrap(encode(first)), wrap(encode(second)), wrap(encode(third)))
}

// clean — a value class gives a value its type; a typed function asks its callers for it
fun cleanTyped(route: Route, first: Double, second: Double, third: Double) {
    extend(route, Meters(first))
    extend(route, Meters(second))
    extend(route, Meters(third))
}
