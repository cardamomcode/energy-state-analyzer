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

// flagged — the only argument of a function counts too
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

// clean — a function this file does not define: the file cannot say whose it is
function cleanComposed(first: Item, second: Item, third: Item) {
    return [wrap(encode(first)), wrap(encode(second)), wrap(encode(third))];
}

// flagged — every caller takes the same part of the result
function flaggedGuessed(first: string, second: string, third: string) {
    return [guessType(first)[0], guessType(second)[0], guessType(third)[0]];
}

// flagged — every caller handles the result with the same method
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

// clean — a method on a value and a built-in: this file defines neither
function cleanLibraryConstants(headers: Headers, first: string, second: string, third: string) {
    const kinds = [headers.get("accept", ""), headers.get("content-type", ""), headers.get("etag", "")];
    const sizes = [parseInt(first, 10), parseInt(second, 10), parseInt(third, 10)];
    return [kinds, sizes];
}

// the functions the cases above call: a finding is reported at the definition
function loadDistribution(wheel: Wheel, name: string) {
    return wheel.distributions[name];
}

function openStore(path: string, mode: string) {
    return new Store(path, mode);
}

function saveRecord(store: Store, record: Stored) {
    store.records.push(record);
}

function enqueue(queue: Queue, job: string) {
    queue.jobs.push(job);
}

function guessType(path: string) {
    return mime.guess(path);
}

function readLine(source: Source) {
    return source.next();
}

function findUser(id: Id) {
    return users.get(id);
}
