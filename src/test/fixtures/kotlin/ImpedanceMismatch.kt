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

// flagged — the only argument of a function counts too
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

// clean — a function this file does not define: the file cannot say whose it is
fun cleanComposed(first: Item, second: Item, third: Item): List<Wrapped> {
    return listOf(wrap(encode(first)), wrap(encode(second)), wrap(encode(third)))
}

// clean — a value class gives a value its type; a typed function asks its callers for it
fun cleanTyped(route: Route, first: Double, second: Double, third: Double) {
    extend(route, Meters(first))
    extend(route, Meters(second))
    extend(route, Meters(third))
}

// flagged — every caller handles the result with the same method
fun flaggedTrimmed(first: Source, second: Source, third: Source): List<String> {
    return listOf(readLine(first).trim(), readLine(second).trim(), readLine(third).trim())
}

// clean — each caller does its own work on the result
fun cleanHandledApart(first: Id, second: Id, third: Id): List<Any?> {
    return listOf(findUser(first).get("name"), findUser(second).get("mail"), findUser(third))
}

// clean — a method on a value: chaining is how the value is used
fun cleanChained(counts: Counts, first: Key, second: Key, third: Key): List<Int> {
    return listOf(counts.get(first).total(), counts.get(second).total(), counts.get(third).total())
}

// clean — a method on a value and a built-in: this file defines neither
fun cleanLibraryConstants(headers: Headers, first: Int, second: Int, third: Int): List<Any> {
    val kinds = listOf(headers.get("accept", ""), headers.get("content-type", ""), headers.get("etag", ""))
    val sizes = listOf(maxOf(first, 0), maxOf(second, 0), maxOf(third, 0))
    return kinds + sizes
}

// the functions the cases above call: a finding is reported at the definition
fun loadDistribution(wheel: Wheel, name: String): Distribution {
    return wheel.find(name)
}

fun openStore(path: String, mode: String, create: Boolean = true): Store {
    return Store(path, mode, create)
}

fun saveRecord(store: Store, record: Stored) {
    store.add(record)
}

fun enqueue(queue: Queue, job: String) {
    queue.add(job)
}

fun extend(route: Route, length: Meters) {
    route.add(length)
}

fun readLine(source: Source): String {
    return source.next()
}

fun findUser(id: Id): User {
    return users.getValue(id)
}
