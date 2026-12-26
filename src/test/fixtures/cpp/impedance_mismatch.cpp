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
