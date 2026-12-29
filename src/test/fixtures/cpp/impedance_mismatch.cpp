// flagged — every caller converts the name in the same way before the lookup
Distribution flaggedWheelLookup(const Wheel& wheel, const std::string& name) {
    return loadDistribution(wheel, canonicalize(name));
}

Distribution flaggedLazyLookup(const Wheel& wheel, const Request& request) {
    return loadDistribution(wheel, canonicalize(request.name));
}

Distribution flaggedCachedLookup(const Cache& cache, const std::string& name) {
    auto wheel = cache.find(name);
    return loadDistribution(wheel, canonicalize(name));
}

// flagged — every caller passes the same constant
Store flaggedReadSettings(const std::string& path) {
    return openStore(path, "readonly");
}

Store flaggedReadHistory(const std::string& path) {
    return openStore(path, "readonly");
}

Store flaggedReadIndex(const Root& root) {
    return openStore(root.index, "readonly");
}

Store cleanWriteJournal(const std::string& path) {
    return openStore(path, "append");
}

// flagged at the definition — the file defines the function, so its only argument counts
std::string describe(const std::string& label) {
    return "[" + label + "]";
}

std::string flaggedHeading(const Title& title) {
    return describe(title.text());
}

std::string flaggedFooter(const Note& note) {
    return describe(note.text());
}

std::string flaggedCaption(const Figure& figure) {
    return describe(figure.caption.text());
}

// clean — the callers convert in different ways
void cleanEncoded(Store& store, const Record& record) {
    saveRecord(store, encode(record));
}

void cleanCompressed(Store& store, const Record& record) {
    saveRecord(store, compress(record));
}

void cleanPlain(Store& store, const Record& record) {
    saveRecord(store, record);
}

// clean — two calls are too few to agree
void cleanFirstOfTwo(Queue& queue, const Job& job) {
    enqueue(queue, serialize(job));
}

void cleanSecondOfTwo(Queue& queue, const Job& job) {
    enqueue(queue, serialize(job));
}

// clean — the only argument of a function defined elsewhere: composing, not adapting
std::vector<Wrapped> cleanComposed(const Item& first, const Item& second, const Item& third) {
    return {wrap(encode(first)), wrap(encode(second)), wrap(encode(third))};
}

// clean — ownership dictates the move, not the shape of the function
void cleanDictated(Index& index, Key first, Key second, Key third) {
    registerKey(index, std::move(first));
    registerKey(index, std::move(second));
    registerKey(index, std::move(third));
}

// flagged at the first call — every caller handles the result with the same method
std::vector<std::string> flaggedTrimmed(const Source& first, const Source& second, const Source& third) {
    return {readLine(first).trimmed(), readLine(second).trimmed(), readLine(third).trimmed()};
}

// clean — each caller does its own work on the result
std::vector<std::string> cleanHandledApart(Id first, Id second, Id third) {
    return {findUser(first).get("name"), findUser(second).get("mail"), findUser(third).name};
}

// clean — a method on a value: chaining is how the value is used
std::vector<int> cleanChained(Counts& counts, Key first, Key second, Key third) {
    return {counts.get(first).total(), counts.get(second).total(), counts.get(third).total()};
}

// clean — a constant passed to a method on a value, and to a built-in: how each is meant to be called
std::vector<int> cleanLibraryConstants(const Headers& headers, int first, int second, int third) {
    headers.get("accept", "");
    headers.get("content-type", "");
    headers.get("etag", "");
    return {std::max(first, 0), std::max(second, 0), std::max(third, 0)};
}

// flagged separately — a method calls the overloads of its class by their plain name
class FlaggedOverloadedStore {
    void put(const Text& value) {}

    void put(const Text& value, const Mode& mode) {}

    void fill() {
        put(encode(a));
        put(encode(b));
        put(encode(c));
        put(a, encode(b));
        put(c, encode(d));
        put(e, encode(f));
    }
};

// flagged together — one overload has a default value, so the calls cannot be told apart
void flaggedDefaulted(int value) {}

void flaggedDefaulted(const char* value, const char* mode = "x") {}

void flaggedDefaultedCalls() {
    flaggedDefaulted(encode(a));
    flaggedDefaulted(encode(b));
    flaggedDefaulted(encode(c));
}
