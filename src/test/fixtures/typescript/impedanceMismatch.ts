// flagged — every caller converts the name in the same way before the lookup
function flaggedWheelLookup(wheel: Wheel, name: string) {
    return loadDistribution(wheel, canonicalize(name));
}

function flaggedLazyLookup(wheel: Wheel, request: Request) {
    return loadDistribution(wheel, canonicalize(request.name));
}

function flaggedCachedLookup(cache: Cache, name: string) {
    const wheel = cache.find(name);
    return loadDistribution(wheel, canonicalize(name));
}

// flagged — every caller passes the same constant
function flaggedReadSettings(path: string) {
    return openStore(path, "readonly");
}

function flaggedReadHistory(path: string) {
    return openStore(path, "readonly");
}

function flaggedReadIndex(root: Root) {
    return openStore(root.index, "readonly");
}

function cleanWriteJournal(path: string) {
    return openStore(path, "append");
}

// flagged at the definition — the file defines the function, so its only argument counts
function describe(label: string) {
    return "[" + label + "]";
}

function flaggedHeading(title: string) {
    return describe(title.trim());
}

function flaggedFooter(note: string) {
    return describe(note.trim());
}

function flaggedCaption(figure: Figure) {
    return describe(figure.caption.trim());
}

// clean — the callers convert in different ways
function cleanEncoded(store: Store, record: StoredRecord) {
    saveRecord(store, encode(record));
}

function cleanCompressed(store: Store, record: StoredRecord) {
    saveRecord(store, compress(record));
}

function cleanPlain(store: Store, record: StoredRecord) {
    saveRecord(store, record);
}

// clean — two calls are too few to agree
function cleanFirstOfTwo(queue: Queue, job: Job) {
    enqueue(queue, serialize(job));
}

function cleanSecondOfTwo(queue: Queue, job: Job) {
    enqueue(queue, serialize(job));
}

// clean — the only argument of a function defined elsewhere: composing, not adapting
function cleanComposed(first: Item, second: Item, third: Item) {
    return [wrap(encode(first)), wrap(encode(second)), wrap(encode(third))];
}

// flagged at the first call — every caller takes the same part of the result
function flaggedGuessed(first: string, second: string, third: string) {
    return [guessType(first)[0], guessType(second)[0], guessType(third)[0]];
}

// flagged at the first call — every caller handles the result with the same method
function flaggedTrimmed(first: Source, second: Source, third: Source) {
    return [readLine(first).trim(), readLine(second).trim(), readLine(third).trim()];
}

// clean — each caller does its own work on the result
function cleanHandledApart(first: Id, second: Id, third: Id) {
    return [findUser(first).get("name"), findUser(second).get("mail"), findUser(third)];
}

// clean — a method on a value: chaining is how the value is used
function cleanChained(counts: Counts, first: Key, second: Key, third: Key) {
    return [counts.get(first).total(), counts.get(second).total(), counts.get(third).total()];
}
