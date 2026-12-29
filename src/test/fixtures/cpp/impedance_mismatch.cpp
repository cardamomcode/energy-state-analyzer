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

// flagged — the only argument of a function counts too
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

// clean — a function this file does not define: the file cannot say whose it is
std::vector<Wrapped> cleanComposed(const Item& first, const Item& second, const Item& third) {
    return {wrap(encode(first)), wrap(encode(second)), wrap(encode(third))};
}

// clean — ownership dictates the move, not the shape of the function
void cleanDictated(Index& index, Key first, Key second, Key third) {
    registerKey(index, std::move(first));
    registerKey(index, std::move(second));
    registerKey(index, std::move(third));
}

// flagged — every caller handles the result with the same method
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

// clean — a method on a value and a built-in: this file defines neither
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

// clean — one overload has a default value, so the file does not prove which one a call calls
void cleanDefaulted(int value) {}

void cleanDefaulted(const char* value, const char* mode = "x") {}

void cleanDefaultedCalls() {
    cleanDefaulted(encode(a));
    cleanDefaulted(encode(b));
    cleanDefaulted(encode(c));
}

// the functions the cases above call: a finding is reported at the definition
Distribution loadDistribution(const Wheel& wheel, const std::string& name) {
    return wheel.find(name);
}

Store openStore(const std::string& path, const std::string& mode) {
    return Store(path, mode);
}

void saveRecord(Store& store, const Stored& record) {
    store.push(record);
}

void enqueue(Queue& queue, const Bytes& job) {
    queue.push(job);
}

void registerKey(Index& index, Key key) {
    index.insert(key);
}

Line readLine(const Source& source) {
    return source.next();
}

User findUser(Id id) {
    return users.at(id);
}

// flagged — a method written outside its class belongs to the class it names
void FlaggedLedger::record(const Key& key, const Text& value) {
    entries.push(key, value);
}

void FlaggedLedger::fill(const Key& first, const Key& second, const Key& third) {
    this->record(first, canonicalize(first));
    this->record(second, canonicalize(second));
    this->record(third, canonicalize(third));
}

// clean — the method is another class's
void CleanArchive::append(const Key& key, const Text& value) {
    entries.push(key, value);
}

void CleanJournal::fill(const Key& first, const Key& second, const Key& third) {
    this->append(first, canonicalize(first));
    this->append(second, canonicalize(second));
    this->append(third, canonicalize(third));
}
